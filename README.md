# gcp-metrics

CLI tool to fetch CPU and memory metrics from GCP Monitoring using the official Google Cloud Rust SDK. Supports both VM/node-level and Kubernetes pod/container-level metrics.

Pod metrics are displayed as a per-container resource table showing **request**, **usage**, **limit**, and **utilization** side by side.

## Prerequisites

- Rust toolchain (1.70+)
- A GCP project with Compute Engine or GKE resources
- Authenticated via Application Default Credentials:

```bash
gcloud auth application-default login
```

## Build

```bash
cargo build --release
```

## Usage

```bash
# Fetch all metrics (node + pod)
cargo run -- -p my-gcp-project

# Node-only metrics
cargo run -- -p my-gcp-project -s node

# Pod/container-only metrics
cargo run -- -p my-gcp-project -s pod

# Filter by pod name (substring match)
cargo run -- -p my-gcp-project -s pod --pod api-server

# Filter by namespace
cargo run -- -p my-gcp-project -s pod -n production

# Filter by cluster
cargo run -- -p my-gcp-project -s pod -c prod-cluster

# Combine filters
cargo run -- -p my-gcp-project -s pod --pod api -n default -c prod-cluster -m 30

# Custom time window (last 15 minutes)
cargo run -- -p my-gcp-project -m 15

# Using environment variable for project
PROJECT_ID=my-gcp-project cargo run -- -s pod
```

## Options

| Flag | Description | Default |
|------|-------------|---------|
| `-p, --project` | GCP project ID (or set `PROJECT_ID` env var) | required |
| `-s, --scope` | Metrics scope: `all`, `node`, or `pod` | `all` |
| `-m, --minutes` | Minutes of history to fetch | `60` |
| `--pod` | Filter by pod name (substring match) | none |
| `-n, --namespace` | Filter by namespace | none |
| `-c, --cluster` | Filter by cluster name | none |
| `--cpu-limits` | CPU limit policy: `recommend` or `ignore` | `recommend` |

## Metrics collected

### Node scope (`-s node`)

**VM metrics** are displayed as raw data points (up to 5 per time series):

| Metric | Description |
|--------|-------------|
| VM CPU Utilization | Compute Engine CPU (0.0–1.0) |
| VM CPU Usage Time | Compute Engine CPU seconds/second |

**K8s node metrics** are aggregated per node with percentile analysis and sizing verdicts:

| Metric | Description |
|--------|-------------|
| CPU Allocatable Utilization | Node CPU vs allocatable (p50/p95/p99/max + verdict) |
| Memory Allocatable Utilization | Node memory vs allocatable (p50/p95/p99/max + verdict) |
| CPU Core Usage Time | Absolute CPU core usage (min/avg/p95/max) |
| Memory Used Bytes | Absolute memory usage (min/avg/p95/max) |

#### Node verdict methodology

Node-level thresholds are tuned for cluster capacity planning. They require **sustained** high utilization to trigger INCREASE (avoiding false alarms from transient spikes), and use a **longer observation gate** for DECREASE (nodes need more confidence than pods due to binpacking and scheduling constraints).

##### CPU (uses p95 of allocatable utilization, sustained-high guard)

| Verdict | Condition |
|---------|-----------|
| `▲ INCREASE` | p95 > 85% AND p50 > 50% (sustained pressure, not just spikes) |
| `▼ DECREASE` | p95 < 30% AND p50 < 15% |
| `✓ OK` | otherwise |

##### Memory (uses p95/p99 — earlier warning for eviction risk)

| Verdict | Condition |
|---------|-----------|
| `▲ INCREASE` | p95 > 85%, OR (p99 > 90% AND p50 > 70%) |
| `▼ DECREASE` | p99 < 40% AND p50 < 20% |
| `✓ OK` | otherwise |

### Pod scope (`-s pod`)

Per-container resource report with:

- **Request / Limit**: configured values from the pod spec
- **Usage (min / avg / p95 / max)**: actual consumption with percentile breakdown
- **vs Request / vs Limit (p50 / p95 / p99 / max)**: utilization percentiles
- **Sizing verdict**: actionable recommendation per resource
- **Data quality indicator**: warns if observation window is too short

### Verdict methodology

Aligned with VPA and KRR best practices. CPU and memory use **different thresholds** because CPU is compressible (throttling) while memory is incompressible (OOM kill).

#### CPU (uses p95 of utilization)

| Verdict | Condition |
|---------|-----------|
| `▲ INCREASE` | p95 of request utilization > 90% |
| `▼ DECREASE` | p95 < 50% AND p50 < 20% |
| `✓ OK` | otherwise |

#### Memory (uses p99 of utilization — more conservative)

| Verdict | Condition |
|---------|-----------|
| `▲ INCREASE` | p99 of request utilization > 90%, or restarts > 0 in window |
| `▼ DECREASE` | p99 < 60% AND p50 < 30% |
| `✓ OK` | otherwise |

### Safety guards

- **Pod DECREASE verdicts are gated** on observation window >= 24h and >= 30 samples. **Node DECREASE verdicts** require >= 72h and >= 50 samples per node (nodes need more confidence due to binpacking and scheduling). With shorter windows, the tool reports `✓ OK (would suggest ▼ DECREASE with longer window)`.
- **Restart count** is computed as `delta = max - min` of the cumulative counter over the window, not the raw value (avoids false positives from old restarts).
- **CPU limits** can be set to `--cpu-limits=ignore` following the common practice of not setting CPU limits to avoid throttling.

## Notes

- GKE metrics (`kubernetes.io/*`) are available out of the box on GKE clusters.
- The `--pod` flag uses regex substring matching in the monitoring filter.
- Pod output aggregates **all data points** across the window with full percentile analysis (p50/p95/p99/max).
- K8s node output aggregates all data points per node with percentile analysis and verdicts. VM metrics show up to 5 raw data points.
- For reliable sizing recommendations, use a window of at least 7 days (`-m 10080`).
