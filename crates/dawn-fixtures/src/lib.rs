//! Deterministic synthetic scenarios for validating interval and benchmark plumbing.

use dawn_core::{InclusiveInterval, IntervalError};

#[derive(Debug, Clone)]
pub struct SyntheticScenario {
    pub id: &'static str,
    pub interval: InclusiveInterval,
    pub target_count: usize,
}

pub fn smoke_scenario() -> Result<SyntheticScenario, IntervalError> {
    Ok(SyntheticScenario {
        id: "synthetic-smoke-v1",
        interval: InclusiveInterval::new(100, 355)?,
        target_count: 4,
    })
}
