//! Chain-independent types for bounded-interval research experiments.

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InclusiveInterval {
    lower: u128,
    upper: u128,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum IntervalError {
    #[error("interval lower bound exceeds upper bound")]
    Reversed,
    #[error("interval width cannot be represented as u128")]
    WidthOverflow,
}

impl InclusiveInterval {
    pub fn new(lower: u128, upper: u128) -> Result<Self, IntervalError> {
        if lower > upper { return Err(IntervalError::Reversed); }
        upper.checked_sub(lower).and_then(|n| n.checked_add(1))
            .ok_or(IntervalError::WidthOverflow)?;
        Ok(Self { lower, upper })
    }

    pub fn lower(self) -> u128 { self.lower }
    pub fn upper(self) -> u128 { self.upper }
    pub fn width(self) -> u128 { self.upper - self.lower + 1 }
    pub fn contains(self, value: u128) -> bool { (self.lower..=self.upper).contains(&value) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_inclusive_width() {
        let interval = InclusiveInterval::new(10, 19).unwrap();
        assert_eq!(interval.width(), 10);
        assert!(interval.contains(10));
        assert!(interval.contains(19));
        assert!(!interval.contains(20));
    }

    #[test]
    fn rejects_reversed_interval() {
        assert_eq!(InclusiveInterval::new(2, 1), Err(IntervalError::Reversed));
    }

    #[test]
    fn rejects_width_overflow() {
        assert_eq!(InclusiveInterval::new(0, u128::MAX), Err(IntervalError::WidthOverflow));
    }
}
