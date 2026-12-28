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
}

impl Gate {
    pub fn was_seen_failing(&self) -> bool {
        self.proven != Proof::Never
    }
}
