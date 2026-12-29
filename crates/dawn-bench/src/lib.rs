//! Reproducible benchmark result types. This crate records measurements; it does not
//! implement private-key recovery or production-curve search.

use std::time::Duration;

#[derive(Debug, Clone)]
pub struct BenchmarkRecord {
    pub fixture_id: String,
    pub target_count: usize,
    pub worker_count: usize,
    pub operations: u64,
    pub elapsed: Duration,
    pub peak_memory_bytes: Option<u64>,
    pub verified_fixture_results: usize,
}

impl BenchmarkRecord {
    pub fn operations_per_second(&self) -> Option<f64> {
        let seconds = self.elapsed.as_secs_f64();
        (seconds > 0.0).then_some(self.operations as f64 / seconds)
    }
}
