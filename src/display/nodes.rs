use std::collections::HashMap;

use anyhow::Result;
use google_cloud_monitoring_v3::client::MetricService;
use google_cloud_monitoring_v3::model::TimeInterval;

use crate::analysis::{self, Verdict, MIN_MINUTES_NODE_DECREASE, MIN_SAMPLES_NODE_DECREASE};
use crate::cli::Args;
use crate::fmt::{self, format_node_value};
use crate::gcp;
use crate::model::{self, NodeField, NodeKey, NodeMetrics};

pub(crate) async fn fetch_and_display_nodes(
    client: &MetricService,
    args: &Args,
    interval: TimeInterval,
) -> Result<()> {
    for query in model::VM_METRICS {
        let filter = gcp::build_node_filter(query.filter, args);
        println!("\n=== {} ===", query.label);

        let series = gcp::fetch_raw(client, &args.project, &filter, interval.clone()).await?;
        if series.is_empty() {
            println!("  No data points found.");
            continue;
        }

        for ts in &series {
            println!(
                "\n  instance={} zone={}",
                gcp::get_label(ts, "instance_id"),
                gcp::get_label(ts, "zone")
            );
            for point in ts.points.iter().take(5) {
                let time_str = point
                    .interval
                    .as_ref()
                    .and_then(|i| i.end_time.as_ref())
                    .map(|t| String::from(*t))
                    .unwrap_or_else(|| "N/A".into());
                let value = point.value.as_ref().map(|v| format_node_value(v));
                println!("    {} -> {}", time_str, value.unwrap_or("N/A".into()));
            }
            if ts.points.len() > 5 {
                println!("    ... ({} more points)", ts.points.len() - 5);
            }
        }
    }

    // ── K8s node metrics: aggregate per node with percentiles and verdicts ──
    let mut nodes: HashMap<NodeKey, NodeMetrics> = HashMap::new();

    for (metric_type, field) in model::K8S_NODE_METRIC_TYPES {
        let filter = gcp::build_node_filter(
            &format!(r#"metric.type = "{metric_type}""#),
            args,
        );
        let series = gcp::fetch_raw(client, &args.project, &filter, interval.clone()).await?;

        for ts in &series {
            let key = gcp::node_key(ts);
            let entry = nodes.entry(key).or_default();

            match field {
                NodeField::CpuAllocUtil => {
                    for v in gcp::extract_doubles(ts) {
                        entry.cpu_alloc_util.push(v);
                    }
                }
                NodeField::MemAllocUtil => {
                    for v in gcp::extract_doubles(ts) {
                        entry.mem_alloc_util.push(v);
                    }
                }
                NodeField::CpuCoreUsage => {
                    for v in gcp::extract_doubles(ts) {
                        entry.cpu_core_usage.push(v);
                    }
                }
                NodeField::MemUsedBytes => {
                    for v in gcp::extract_doubles(ts) {
                        entry.mem_used_bytes.push(v);
                    }
                }
            }
        }
    }

    if nodes.is_empty() {
        println!("\nNo K8s node data found.");
        return Ok(());
    }

    for m in nodes.values_mut() {
        m.cpu_alloc_util.prepare();
        m.mem_alloc_util.prepare();
        m.cpu_core_usage.prepare();
        m.mem_used_bytes.prepare();
    }

    let mut keys: Vec<_> = nodes.keys().cloned().collect();
    keys.sort();

    let w = 90;
    let sample_count = nodes
        .values()
        .next()
        .map(|m| m.cpu_alloc_util.count().max(m.mem_alloc_util.count()))
        .unwrap_or(0);
    let quality = analysis::data_quality_label(args.minutes, sample_count);

    println!("\n\n=== K8s Node Analysis ===");
    println!("  Data quality: {}", quality);

    for key in &keys {
        let m = &nodes[key];

        let cpu_v = analysis::node_cpu_verdict(&m.cpu_alloc_util);
        let mem_v = analysis::node_mem_verdict(&m.mem_alloc_util);

        let node_samples = m.cpu_alloc_util.count().max(m.mem_alloc_util.count());
        let short_window = args.minutes < MIN_MINUTES_NODE_DECREASE
            || node_samples < MIN_SAMPLES_NODE_DECREASE;

        println!("\n{}", "━".repeat(w));
        println!("  Node:      {}", key.node);
        println!("  Cluster:   {}", key.cluster);
        println!("  Location:  {}", key.location);
        println!(
            "  Samples:   {} CPU / {} Memory data points",
            m.cpu_alloc_util.count(),
            m.mem_alloc_util.count()
        );
        println!("{}", "━".repeat(w));

        println!("\n  CPU (allocatable utilization)");
        println!("  {}", "─".repeat(w - 2));
        println!("    Utilization:   {}", fmt::stats_pct_line(&m.cpu_alloc_util));
        if !m.cpu_core_usage.is_empty() {
            println!("    Core usage:    {}", fmt::usage_summary(&m.cpu_core_usage, fmt::format_cpu));
        }
        let cpu_verdict_str = if cpu_v == Verdict::Overprovisioned && short_window {
            "✓ OK (would suggest ▼ DECREASE with longer window)".to_string()
        } else {
            cpu_v.to_string()
        };
        println!("    Verdict:       {cpu_verdict_str}");

        println!("\n  MEMORY (allocatable utilization)");
        println!("  {}", "─".repeat(w - 2));
        println!("    Utilization:   {}", fmt::stats_pct_line(&m.mem_alloc_util));
        if !m.mem_used_bytes.is_empty() {
            println!("    Used bytes:    {}", fmt::usage_summary(&m.mem_used_bytes, fmt::format_mem));
        }
        let mem_verdict_str = if mem_v == Verdict::Overprovisioned && short_window {
            "✓ OK (would suggest ▼ DECREASE with longer window)".to_string()
        } else {
            mem_v.to_string()
        };
        println!("    Verdict:       {mem_verdict_str}");

        let verdicts = [&cpu_v, &mem_v];
        let any_increase = verdicts.iter().any(|v| **v == Verdict::TooLow);
        let any_decrease = verdicts.iter().any(|v| **v == Verdict::Overprovisioned);

        println!();
        if any_increase {
            println!("  >>> CAPACITY PRESSURE: node is heavily utilized, consider scaling out or upgrading instance type");
        } else if any_decrease && !short_window {
            println!("  >>> OPTIMIZATION: node is underutilized, consider downsizing or consolidating workloads");
        } else if any_decrease && short_window {
            println!("  >>> Node looks underutilized, but extend observation window (>= 72h) to confirm");
        } else {
            println!("  >>> Node utilization is healthy for the observed window");
        }
        println!("{}", "━".repeat(w));
    }

    println!("\n{} node(s) analyzed.", keys.len());
    println!("\nNode verdict methodology:");
    println!("  CPU uses p95 of allocatable utilization; Memory uses p95/p99 (earlier warning for eviction risk)");
    println!("  ▼ DECREASE verdicts are gated on observation window >= 72h and >= 50 samples per node");
    println!("\n  ▲ INCREASE  — CPU: p95 > 85% and p50 > 50% (sustained) | Memory: p95 > 85% or (p99 > 90% and p50 > 70%)");
    println!("  ✓ OK        — utilization within healthy range");
    println!("  ▼ DECREASE  — CPU: p95 < 30% and p50 < 15% | Memory: p99 < 40% and p50 < 20%");

    Ok(())
}
