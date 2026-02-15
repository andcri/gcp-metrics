use google_cloud_monitoring_v3 as monitoring;

use crate::stats::Stats;

pub(crate) fn format_cpu(v: f64) -> String {
    if v >= 1.0 {
        format!("{v:.2} cores")
    } else {
        format!("{:.0} m", v * 1000.0)
    }
}

pub(crate) fn format_mem(v: f64) -> String {
    let v = v as i64;
    if v > 1_073_741_824 {
        format!("{:.1} Gi", v as f64 / 1_073_741_824.0)
    } else if v > 1_048_576 {
        format!("{:.1} Mi", v as f64 / 1_048_576.0)
    } else if v > 1024 {
        format!("{:.1} Ki", v as f64 / 1024.0)
    } else {
        format!("{v} B")
    }
}

pub(crate) fn format_pct(v: f64) -> String {
    format!("{:.1}%", v * 100.0)
}

pub(crate) fn stats_pct_line(s: &Stats) -> String {
    if s.is_empty() {
        return "—".to_string();
    }
    format!(
        "p50={} | p95={} | p99={} | max={}",
        format_pct(s.p50()),
        format_pct(s.p95()),
        format_pct(s.p99()),
        format_pct(s.max()),
    )
}

pub(crate) fn usage_summary(s: &Stats, fmt: fn(f64) -> String) -> String {
    if s.is_empty() {
        return "—".to_string();
    }
    format!(
        "min={} | avg={} | p95={} | max={}",
        fmt(s.min()),
        fmt(s.avg()),
        fmt(s.p95()),
        fmt(s.max()),
    )
}

pub(crate) fn format_node_value(v: &monitoring::model::TypedValue) -> String {
    if let Some(dv) = v.double_value() {
        format!("{dv:.4}")
    } else if let Some(&iv) = v.int64_value() {
        format_mem(iv as f64)
    } else if let Some(ref dv) = v.distribution_value() {
        format!("mean={:.4} count={}", dv.mean, dv.count)
    } else {
        format!("{v:?}")
    }
}
