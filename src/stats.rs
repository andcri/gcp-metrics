#[derive(Clone, Default)]
pub(crate) struct Stats {
    values: Vec<f64>,
}

impl Stats {
    pub(crate) fn push(&mut self, v: f64) {
        if v.is_finite() {
            self.values.push(v);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub(crate) fn count(&self) -> usize {
        self.values.len()
    }

    pub(crate) fn prepare(&mut self) {
        self.values.sort_unstable_by(|a, b| a.total_cmp(b));
    }

    pub(crate) fn min(&self) -> f64 {
        self.values.iter().copied().reduce(f64::min).unwrap_or(0.0)
    }

    pub(crate) fn max(&self) -> f64 {
        self.values.iter().copied().reduce(f64::max).unwrap_or(0.0)
    }

    pub(crate) fn avg(&self) -> f64 {
        if self.values.is_empty() {
            return 0.0;
        }
        self.values.iter().sum::<f64>() / self.values.len() as f64
    }

    pub(crate) fn percentile(&self, p: f64) -> f64 {
        if self.values.is_empty() {
            return 0.0;
        }
        let n = self.values.len();
        let rank = (p / 100.0 * n as f64).ceil() as usize;
        let idx = rank.saturating_sub(1).min(n - 1);
        self.values[idx]
    }

    pub(crate) fn p50(&self) -> f64 {
        self.percentile(50.0)
    }

    pub(crate) fn p95(&self) -> f64 {
        self.percentile(95.0)
    }

    pub(crate) fn p99(&self) -> f64 {
        self.percentile(99.0)
    }
}

pub(crate) fn restart_delta(stats: &Stats) -> i64 {
    if stats.is_empty() {
        return 0;
    }
    (stats.max() - stats.min()).round() as i64
}
