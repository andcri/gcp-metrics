use std::collections::HashMap;

use anyhow::Result;
use google_cloud_monitoring_v3::client::MetricService;
use google_cloud_monitoring_v3::model::TimeInterval;

use crate::analysis::{self, Verdict, MIN_MINUTES_POD_DECREASE, MIN_SAMPLES_POD_DECREASE};
use crate::cli::Args;
use crate::fmt;
use crate::gcp;
use crate::model::{self, ContainerKey, ContainerMetrics, PodField};
use crate::stats;

pub(crate) async fn fetch_and_display_pods(
    client: &MetricService,
    args: &Args,
    interval: TimeInterval,
) -> Result<()> {
    let mut containers: HashMap<ContainerKey, ContainerMetrics> = HashMap::new();

    for (metric_type, field) in model::POD_METRIC_TYPES {
        let filter = gcp::build_filter(metric_type, args);
        let series = gcp::fetch_raw(client, &args.project, &filter, interval.clone()).await?;

        for ts in &series {
            let key = gcp::container_key(ts);
            let entry = containers.entry(key).or_default();

            match field {
                PodField::CpuUsage => {
                    for v in gcp::extract_doubles(ts) {
                        entry.cpu_usage.push(v);
                    }
                }
                PodField::CpuRequest => entry.cpu_request = gcp::extract_latest_double(ts),
                PodField::CpuLimit => entry.cpu_limit = gcp::extract_latest_double(ts),
                PodField::CpuRequestUtil => {
                    for v in gcp::extract_doubles(ts) {
                        entry.cpu_request_util.push(v);
                    }
                }
                PodField::CpuLimitUtil => {
                    for v in gcp::extract_doubles(ts) {
                        entry.cpu_limit_util.push(v);
                    }
                }
                PodField::MemUsage => {
                    for v in gcp::extract_doubles(ts) {
                        entry.mem_usage.push(v);
                    }
                }
                PodField::MemRequest => entry.mem_request = gcp::extract_latest_double(ts),
                PodField::MemLimit => entry.mem_limit = gcp::extract_latest_double(ts),
                PodField::MemRequestUtil => {
                    for v in gcp::extract_doubles(ts) {
                        entry.mem_request_util.push(v);
                    }
                }
                PodField::MemLimitUtil => {
                    for v in gcp::extract_doubles(ts) {
                        entry.mem_limit_util.push(v);
                    }
                }
                PodField::Restarts => {
                    for v in gcp::extract_doubles(ts) {
                        entry.restarts.push(v);
                    }
                }
            }
        }
    }

    if containers.is_empty() {
        println!("\nNo pod/container data found.");
        if args.pod.is_some() {
            println!("  Check the --pod filter value.");
        }
        return Ok(());
    }

    for m in containers.values_mut() {
        m.cpu_usage.prepare();
        m.cpu_request_util.prepare();
        m.cpu_limit_util.prepare();
        m.mem_usage.prepare();
        m.mem_request_util.prepare();
        m.mem_limit_util.prepare();
        m.restarts.prepare();
    }

    let mut keys: Vec<_> = containers.keys().cloned().collect();
    keys.sort();

    let w = 90;
    let sample_count = containers
        .values()
        .next()
        .map(|m| m.cpu_usage.count().max(m.mem_usage.count()))
        .unwrap_or(0);
    let quality = analysis::data_quality_label(args.minutes, sample_count);

    println!("\n  Data quality: {}", quality);

    for key in &keys {
        let m = &containers[key];
        let r_delta = stats::restart_delta(&m.restarts);

        let cpu_req_v = analysis::cpu_request_verdict(&m.cpu_request_util);
        let cpu_lim_v = analysis::cpu_limit_verdict(&m.cpu_limit_util, &args.cpu_limits);
        let mem_req_v = analysis::mem_request_verdict(&m.mem_request_util, r_delta);
        let mem_lim_v = analysis::mem_limit_verdict(&m.mem_limit_util, r_delta);

        let short_window = args.minutes < MIN_MINUTES_POD_DECREASE
            || sample_count < MIN_SAMPLES_POD_DECREASE;

        println!("\n{}", "━".repeat(w));
        println!("  Pod:       {}/{}", key.namespace, key.pod);
        println!("  Container: {}", key.container);
        println!("  Cluster:   {}", key.cluster);
        if r_delta > 0 {
            println!("  Restarts:  {} in window  ⚠ may indicate OOM kills or crashloops", r_delta);
        } else {
            println!("  Restarts:  0 in window");
        }
        println!(
            "  Samples:   {} CPU / {} Memory data points",
            m.cpu_usage.count(),
            m.mem_usage.count()
        );
        println!("{}", "━".repeat(w));

        // ── CPU ──
        println!("\n  CPU");
        println!("  {}", "─".repeat(w - 2));
        println!(
            "    Request:       {}",
            m.cpu_request.map(fmt::format_cpu).unwrap_or_else(|| "— (not set)".to_string())
        );
        println!(
            "    Limit:         {}",
            m.cpu_limit.map(fmt::format_cpu).unwrap_or_else(|| "— (not set)".to_string())
        );
        println!("    Usage:         {}", fmt::usage_summary(&m.cpu_usage, fmt::format_cpu));
        println!("    vs Request:    {}", fmt::stats_pct_line(&m.cpu_request_util));
        println!("    vs Limit:      {}", fmt::stats_pct_line(&m.cpu_limit_util));
        let cpu_req_str = if cpu_req_v == Verdict::Overprovisioned && short_window {
            "✓ OK (would suggest ▼ DECREASE with longer window)".to_string()
        } else {
            cpu_req_v.to_string()
        };
        println!("    Request sizing:  {cpu_req_str}");
        let cpu_lim_str = if cpu_lim_v == Verdict::TooLow {
            "▲ INCREASE (or consider removing CPU limits to avoid throttling)".to_string()
        } else if cpu_lim_v == Verdict::Overprovisioned && short_window {
            "✓ OK (would suggest ▼ DECREASE with longer window)".to_string()
        } else {
            cpu_lim_v.to_string()
        };
        println!("    Limit sizing:    {cpu_lim_str}");

        // ── Memory ──
        println!("\n  MEMORY");
        println!("  {}", "─".repeat(w - 2));
        println!(
            "    Request:       {}",
            m.mem_request.map(fmt::format_mem).unwrap_or_else(|| "— (not set)".to_string())
        );
        println!(
            "    Limit:         {}",
            m.mem_limit.map(fmt::format_mem).unwrap_or_else(|| "— (not set)".to_string())
        );
        println!("    Usage:         {}", fmt::usage_summary(&m.mem_usage, fmt::format_mem));
        println!("    vs Request:    {}", fmt::stats_pct_line(&m.mem_request_util));
        println!("    vs Limit:      {}", fmt::stats_pct_line(&m.mem_limit_util));
        let mem_req_str = if mem_req_v == Verdict::Overprovisioned && short_window {
            "✓ OK (would suggest ▼ DECREASE with longer window)".to_string()
        } else {
            mem_req_v.to_string()
        };
        println!("    Request sizing:  {mem_req_str}");
        let mem_lim_str = if mem_lim_v == Verdict::Overprovisioned && short_window {
            "✓ OK (would suggest ▼ DECREASE with longer window)".to_string()
        } else {
            mem_lim_v.to_string()
        };
        println!("    Limit sizing:    {mem_lim_str}");

        // ── Summary ──
        let verdicts = [&cpu_req_v, &cpu_lim_v, &mem_req_v, &mem_lim_v];
        let any_increase = verdicts.iter().any(|v| **v == Verdict::TooLow);
        let any_decrease = verdicts.iter().any(|v| **v == Verdict::Overprovisioned);

        println!();
        if any_increase && r_delta > 0 {
            println!("  >>> URGENT: resources are undersized AND container is restarting");
        } else if any_increase {
            println!("  >>> ACTION NEEDED: some resources are undersized, risk of throttling/OOM");
        } else if any_decrease && !short_window {
            println!("  >>> OPTIMIZATION: some resources are oversized, consider reducing to save cost");
        } else if any_decrease && short_window {
            println!("  >>> Resources look oversized, but extend observation window (>= 24h) to confirm");
        } else {
            println!("  >>> Resources are well-sized for the observed window");
        }
        println!("{}", "━".repeat(w));
    }

    println!("\n{} container(s) analyzed.", keys.len());
    println!("\nVerdict methodology (aligned with VPA/KRR best practices):");
    println!("  CPU uses p95 of utilization; Memory uses p99 (more conservative for OOM risk)");
    println!("  Restarts in window are computed as delta (max - min) of cumulative counter");
    println!("  ▼ DECREASE verdicts are gated on observation window >= 24h");
    println!("\n  ▲ INCREASE  — CPU: p95 > 90% of request | Memory: p99 > 90% of request or restarts > 0");
    println!("  ✓ OK        — usage within healthy range");
    println!("  ▼ DECREASE  — CPU: p95 < 50% and p50 < 20% | Memory: p99 < 60% and p50 < 30%");

    Ok(())
}
