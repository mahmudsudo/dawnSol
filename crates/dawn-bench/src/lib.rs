//! Deterministic synthetic workload runner; no interval enumeration or cryptography.

use std::thread;
use std::time::{Duration, Instant};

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

#[derive(Debug, Clone)]
pub struct SyntheticBenchmarkResult {
    pub record: BenchmarkRecord,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchmarkError {
    ZeroWorkers,
    TooManyWorkers,
    ZeroOperations,
    OperationCountOverflow,
}

impl std::fmt::Display for BenchmarkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroWorkers => write!(f, "worker count must be greater than zero"),
            Self::TooManyWorkers => write!(f, "worker count must not exceed 256"),
            Self::ZeroOperations => write!(f, "operations per worker must be greater than zero"),
            Self::OperationCountOverflow => write!(f, "total operation count overflows u64"),
        }
    }
}

impl std::error::Error for BenchmarkError {}

pub fn run_synthetic_benchmark(
    fixture_id: impl Into<String>,
    target_count: usize,
    worker_count: usize,
    operations_per_worker: u64,
) -> Result<SyntheticBenchmarkResult, BenchmarkError> {
    if worker_count == 0 {
        return Err(BenchmarkError::ZeroWorkers);
    }
    if worker_count > 256 {
        return Err(BenchmarkError::TooManyWorkers);
    }
    if operations_per_worker == 0 {
        return Err(BenchmarkError::ZeroOperations);
    }

    let operations = (worker_count as u64)
        .checked_mul(operations_per_worker)
        .ok_or(BenchmarkError::OperationCountOverflow)?;

    let started = Instant::now();
    let checksum = thread::scope(|scope| {
        let handles: Vec<_> = (0..worker_count)
            .map(|index| {
                scope.spawn(move || arithmetic_work(index as u64, operations_per_worker))
            })
            .collect();

        handles
            .into_iter()
            .enumerate()
            .fold(0_u64, |acc, (index, handle)| {
                acc ^ handle
                    .join()
                    .expect("synthetic worker panicked")
                    .rotate_left((index % 64) as u32)
            })
    });
    let elapsed = started.elapsed();

    Ok(SyntheticBenchmarkResult {
        record: BenchmarkRecord {
            fixture_id: fixture_id.into(),
            target_count,
            worker_count,
            operations,
            elapsed,
            peak_memory_bytes: None,
            verified_fixture_results: 0,
        },
        checksum,
    })
}

fn arithmetic_work(worker_index: u64, operations: u64) -> u64 {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64 ^ worker_index;

    for _ in 0..operations {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        state = mixed ^ (mixed >> 31);
    }

    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_exact_operation_count_and_repeatable_checksum() {
        let first = run_synthetic_benchmark("test", 3, 2, 100).unwrap();
        let second = run_synthetic_benchmark("test", 3, 2, 100).unwrap();

        assert_eq!(first.record.operations, 200);
        assert_eq!(first.record.target_count, 3);
        assert_eq!(first.checksum, second.checksum);
    }

    #[test]
    fn rejects_invalid_configuration() {
        assert_eq!(
            run_synthetic_benchmark("test", 1, 0, 10).unwrap_err(),
            BenchmarkError::ZeroWorkers
        );
        assert_eq!(
            run_synthetic_benchmark("test", 1, 1, 0).unwrap_err(),
            BenchmarkError::ZeroOperations
        );
        assert_eq!(
            run_synthetic_benchmark("test", 1, 257, 10).unwrap_err(),
            BenchmarkError::TooManyWorkers
        );
    }
}
