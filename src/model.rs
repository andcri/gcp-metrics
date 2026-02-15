use crate::stats::Stats;

pub(crate) struct VmMetricQuery {
    pub(crate) filter: &'static str,
    pub(crate) label: &'static str,
}

pub(crate) const VM_METRICS: &[VmMetricQuery] = &[
    VmMetricQuery {
        filter: r#"metric.type = "compute.googleapis.com/instance/cpu/utilization""#,
        label: "VM CPU Utilization (0.0-1.0)",
    },
    VmMetricQuery {
        filter: r#"metric.type = "compute.googleapis.com/instance/cpu/usage_time""#,
        label: "VM CPU Usage Time (seconds/second)",
    },
];

pub(crate) enum PodField {
    CpuUsage,
    CpuLimit,
    CpuRequest,
    CpuRequestUtil,
    CpuLimitUtil,
    MemUsage,
    MemLimit,
    MemRequest,
    MemRequestUtil,
    MemLimitUtil,
    Restarts,
}

pub(crate) const POD_METRIC_TYPES: &[(&str, PodField)] = &[
    ("kubernetes.io/container/cpu/core_usage_time", PodField::CpuUsage),
    ("kubernetes.io/container/cpu/limit_cores", PodField::CpuLimit),
    ("kubernetes.io/container/cpu/request_cores", PodField::CpuRequest),
    ("kubernetes.io/container/cpu/limit_utilization", PodField::CpuLimitUtil),
    ("kubernetes.io/container/cpu/request_utilization", PodField::CpuRequestUtil),
    ("kubernetes.io/container/memory/used_bytes", PodField::MemUsage),
    ("kubernetes.io/container/memory/limit_bytes", PodField::MemLimit),
    ("kubernetes.io/container/memory/request_bytes", PodField::MemRequest),
    ("kubernetes.io/container/memory/limit_utilization", PodField::MemLimitUtil),
    ("kubernetes.io/container/memory/request_utilization", PodField::MemRequestUtil),
    ("kubernetes.io/container/restart_count", PodField::Restarts),
];

pub(crate) enum NodeField {
    CpuAllocUtil,
    MemAllocUtil,
    CpuCoreUsage,
    MemUsedBytes,
}

pub(crate) const K8S_NODE_METRIC_TYPES: &[(&str, NodeField)] = &[
    ("kubernetes.io/node/cpu/allocatable_utilization", NodeField::CpuAllocUtil),
    ("kubernetes.io/node/memory/allocatable_utilization", NodeField::MemAllocUtil),
    ("kubernetes.io/node/cpu/core_usage_time", NodeField::CpuCoreUsage),
    ("kubernetes.io/node/memory/used_bytes", NodeField::MemUsedBytes),
];

#[derive(Clone, Hash, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct NodeKey {
    pub(crate) cluster: String,
    pub(crate) node: String,
    pub(crate) location: String,
}

#[derive(Default)]
pub(crate) struct NodeMetrics {
    pub(crate) cpu_alloc_util: Stats,
    pub(crate) mem_alloc_util: Stats,
    pub(crate) cpu_core_usage: Stats,
    pub(crate) mem_used_bytes: Stats,
}

#[derive(Clone, Hash, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct ContainerKey {
    pub(crate) cluster: String,
    pub(crate) namespace: String,
    pub(crate) pod: String,
    pub(crate) container: String,
}

#[derive(Default)]
pub(crate) struct ContainerMetrics {
    pub(crate) cpu_usage: Stats,
    pub(crate) cpu_request: Option<f64>,
    pub(crate) cpu_limit: Option<f64>,
    pub(crate) cpu_request_util: Stats,
    pub(crate) cpu_limit_util: Stats,
    pub(crate) mem_usage: Stats,
    pub(crate) mem_request: Option<f64>,
    pub(crate) mem_limit: Option<f64>,
    pub(crate) mem_request_util: Stats,
    pub(crate) mem_limit_util: Stats,
    pub(crate) restarts: Stats,
}
