use std::fmt;

use crate::cli::CpuLimitPolicy;
use crate::stats::Stats;

pub(crate) const MIN_MINUTES_POD_DECREASE: u32 = 1440;
pub(crate) const MIN_SAMPLES_POD_DECREASE: usize = 30;
pub(crate) const MIN_MINUTES_NODE_DECREASE: u32 = 4320;
pub(crate) const MIN_SAMPLES_NODE_DECREASE: usize = 50;

#[derive(PartialEq)]
pub(crate) enum Verdict {
    TooLow,
    Good,
    Overprovisioned,
    NoData,
    Skipped,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::TooLow => write!(f, "▲ INCREASE"),
            Verdict::Good => write!(f, "✓ OK"),
            Verdict::Overprovisioned => write!(f, "▼ DECREASE"),
            Verdict::NoData => write!(f, "? no data"),
            Verdict::Skipped => write!(f, "— skipped (policy)"),
        }
    }
}

pub(crate) fn cpu_request_verdict(util: &Stats) -> Verdict {
    if util.is_empty() { return Verdict::NoData; }
    let p95 = util.p95();
    let p50 = util.p50();
    if p95 > 0.90 {
        Verdict::TooLow
    } else if p95 < 0.50 && p50 < 0.20 {
        Verdict::Overprovisioned
    } else {
        Verdict::Good
    }
}

pub(crate) fn cpu_limit_verdict(util: &Stats, policy: &CpuLimitPolicy) -> Verdict {
    if matches!(policy, CpuLimitPolicy::Ignore) { return Verdict::Skipped; }
    if util.is_empty() { return Verdict::NoData; }
    let p95 = util.p95();
    if p95 > 0.90 {
        Verdict::TooLow
    } else if p95 < 0.70 {
        Verdict::Overprovisioned
    } else {
        Verdict::Good
    }
}

pub(crate) fn mem_request_verdict(util: &Stats, restart_delta: i64) -> Verdict {
    if util.is_empty() { return Verdict::NoData; }
    let p99 = util.p99();
    let p50 = util.p50();
    if p99 > 0.90 || restart_delta > 0 {
        Verdict::TooLow
    } else if p99 < 0.60 && p50 < 0.30 {
        Verdict::Overprovisioned
    } else {
        Verdict::Good
    }
}

pub(crate) fn mem_limit_verdict(util: &Stats, restart_delta: i64) -> Verdict {
    if util.is_empty() { return Verdict::NoData; }
    let p99 = util.p99();
    if p99 > 0.95 || restart_delta > 0 {
        Verdict::TooLow
    } else if p99 < 0.50 {
        Verdict::Overprovisioned
    } else {
        Verdict::Good
    }
}

pub(crate) fn node_cpu_verdict(util: &Stats) -> Verdict {
    if util.is_empty() { return Verdict::NoData; }
    let p95 = util.p95();
    let p50 = util.p50();
    if p95 > 0.85 && p50 > 0.50 {
        Verdict::TooLow
    } else if p95 < 0.30 && p50 < 0.15 {
        Verdict::Overprovisioned
    } else {
        Verdict::Good
    }
}

pub(crate) fn node_mem_verdict(util: &Stats) -> Verdict {
    if util.is_empty() { return Verdict::NoData; }
    let p95 = util.p95();
    let p99 = util.p99();
    let p50 = util.p50();
    if p95 > 0.85 || (p99 > 0.90 && p50 > 0.70) {
        Verdict::TooLow
    } else if p99 < 0.40 && p50 < 0.20 {
        Verdict::Overprovisioned
    } else {
        Verdict::Good
    }
}

pub(crate) fn data_quality_label(minutes: u32, sample_count: usize) -> &'static str {
    if minutes >= 10080 && sample_count >= 100 {
        "HIGH (>= 7d)"
    } else if minutes >= 1440 && sample_count >= 30 {
        "MEDIUM (>= 24h)"
    } else {
        "LOW (< 24h) — recommendations may be unreliable, prefer >= 7d"
    }
}
