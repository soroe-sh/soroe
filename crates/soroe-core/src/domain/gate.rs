use std::fmt;

use super::{AtLeastOne, Day, DecisionId, GateId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    Never,
    On(Day),
}

impl Proof {
    pub const NEVER: &str = "never";

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            Self::NEVER => Some(Self::Never),
            day => Day::parse(day).map(Self::On),
        }
    }
}

impl fmt::Display for Proof {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Never => f.write_str(Self::NEVER),
            Self::On(day) => day.fmt(f),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    pub id: GateId,
    pub title: String,
    pub enforces: AtLeastOne<DecisionId>,
    pub command: String,
    pub proven: Proof,
    pub written_proof: String,
}

impl Gate {
    pub fn was_seen_failing(&self) -> bool {
        self.proven != Proof::Never
    }

    pub fn was_seen_failing_since(&self, day: &Day) -> bool {
        match &self.proven {
            Proof::Never => false,
            Proof::On(proven) => proven >= day,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proven(proof: &str) -> Gate {
        Gate {
            id: GateId::parse("cents-only").unwrap(),
            title: "Amounts in cents".to_string(),
            enforces: AtLeastOne::from_vec(vec![DecisionId::parse("D-0001").unwrap()]).unwrap(),
            command: "cargo test".to_string(),
            proven: Proof::parse(proof).unwrap(),
            written_proof: String::new(),
        }
    }

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    #[test]
    fn a_gate_proven_on_or_after_a_day_was_seen_failing_since_that_day() {
        assert!(proven("2026-12-21").was_seen_failing_since(&day("2026-12-21")));
        assert!(proven("2026-12-22").was_seen_failing_since(&day("2026-12-21")));
        assert!(!proven("2026-12-20").was_seen_failing_since(&day("2026-12-21")));
        assert!(!proven("never").was_seen_failing_since(&day("2026-12-21")));
    }
}
