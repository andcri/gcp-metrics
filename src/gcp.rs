use anyhow::{Context, Result};
use chrono::Utc;
use google_cloud_monitoring_v3 as monitoring;
use google_cloud_wkt::Timestamp;
use monitoring::client::MetricService;
use monitoring::model::list_time_series_request::TimeSeriesView;
use monitoring::model::{TimeInterval, TimeSeries};

use crate::cli::Args;
use crate::model::{ContainerKey, NodeKey};

pub(crate) fn get_label<'a>(ts: &'a TimeSeries, key: &str) -> &'a str {
    ts.resource
        .as_ref()
        .and_then(|r| r.labels.get(key))
        .map(|s| s.as_str())
        .unwrap_or("?")
}

pub(crate) fn node_key(ts: &TimeSeries) -> NodeKey {
    NodeKey {
        cluster: get_label(ts, "cluster_name").to_string(),
        node: get_label(ts, "node_name").to_string(),
        location: get_label(ts, "location").to_string(),
    }
}

pub(crate) fn container_key(ts: &TimeSeries) -> ContainerKey {
    ContainerKey {
        cluster: get_label(ts, "cluster_name").to_string(),
        namespace: get_label(ts, "namespace_name").to_string(),
        pod: get_label(ts, "pod_name").to_string(),
        container: get_label(ts, "container_name").to_string(),
    }
}

pub(crate) fn extract_doubles(ts: &TimeSeries) -> impl Iterator<Item = f64> + '_ {
    ts.points.iter().filter_map(|p| {
        p.value.as_ref().and_then(|v| {
            v.double_value()
                .copied()
                .or_else(|| v.int64_value().map(|&i| i as f64))
        })
    })
}

// Assumes points sorted newest-first (GCP default).
pub(crate) fn extract_latest_double(ts: &TimeSeries) -> Option<f64> {
    ts.points.first().and_then(|p| {
        p.value.as_ref().and_then(|v| {
            v.double_value()
                .copied()
                .or_else(|| v.int64_value().map(|&i| i as f64))
        })
    })
}

pub(crate) fn build_filter(metric_type: &str, args: &Args) -> String {
    let mut f = format!(r#"metric.type = "{metric_type}""#);
    if let Some(ref pod) = args.pod {
        f.push_str(&format!(
            r#" AND resource.labels.pod_name = monitoring.regex.full_match(".*{pod}.*")"#
        ));
    }
    if let Some(ref ns) = args.namespace {
        f.push_str(&format!(r#" AND resource.labels.namespace_name = "{ns}""#));
    }
    if let Some(ref cluster) = args.cluster {
        f.push_str(&format!(r#" AND resource.labels.cluster_name = "{cluster}""#));
    }
    f
}

pub(crate) fn build_node_filter(base_filter: &str, args: &Args) -> String {
    let mut f = base_filter.to_string();
    if let Some(ref cluster) = args.cluster {
        f.push_str(&format!(r#" AND resource.labels.cluster_name = "{cluster}""#));
    }
    f
}

pub(crate) async fn fetch_raw(
    client: &MetricService,
    project: &str,
    filter: &str,
    interval: TimeInterval,
) -> Result<Vec<TimeSeries>> {
    let response = client
        .list_time_series()
        .set_name(format!("projects/{project}"))
        .set_filter(filter)
        .set_interval(interval)
        .set_view(TimeSeriesView::Full)
        .send()
        .await
        .context("GCP Monitoring list_time_series failed")?;
    Ok(response.time_series)
}

pub(crate) fn make_interval(minutes: u32) -> Result<TimeInterval> {
    let now = Utc::now();
    let start = now - chrono::Duration::minutes(minutes as i64);

    let end_ts = Timestamp::new(now.timestamp(), now.timestamp_subsec_nanos() as i32)
        .context("invalid end timestamp")?;
    let start_ts = Timestamp::new(start.timestamp(), start.timestamp_subsec_nanos() as i32)
        .context("invalid start timestamp")?;

    let mut interval = TimeInterval::default();
    interval.end_time = Some(end_ts);
    interval.start_time = Some(start_ts);
    Ok(interval)
}
