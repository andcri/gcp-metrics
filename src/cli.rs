use clap::{Parser, ValueEnum};

#[derive(Clone, ValueEnum)]
pub(crate) enum Scope {
    All,
    Node,
    Pod,
}

#[derive(Clone, ValueEnum)]
pub(crate) enum CpuLimitPolicy {
    Recommend,
    Ignore,
}

#[derive(Parser)]
#[command(about = "Fetch CPU and memory metrics from GCP Monitoring (VMs and Kubernetes)")]
pub(crate) struct Args {
    /// GCP project ID
    #[arg(short, long, env = "PROJECT_ID")]
    pub(crate) project: String,

    /// How many minutes of history to fetch
    #[arg(short, long, default_value_t = 60)]
    pub(crate) minutes: u32,

    /// Which metrics to fetch: all, node, or pod
    #[arg(short, long, value_enum, default_value_t = Scope::All)]
    pub(crate) scope: Scope,

    /// Filter by pod name (substring match, pod scope only)
    #[arg(long)]
    pub(crate) pod: Option<String>,

    /// Filter by namespace (pod scope only)
    #[arg(short, long)]
    pub(crate) namespace: Option<String>,

    /// Filter by cluster name
    #[arg(short, long)]
    pub(crate) cluster: Option<String>,

    /// CPU limit policy: recommend (show verdicts) or ignore (skip CPU limit analysis)
    #[arg(long, value_enum, default_value_t = CpuLimitPolicy::Recommend)]
    pub(crate) cpu_limits: CpuLimitPolicy,
}
