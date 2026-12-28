use std::fmt;

use super::{Day, DecisionId, ScopeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Proposed,
    Accepted,
    Replaced,
    Rejected,
}

impl Status {
    pub const CHOICES: &str = "proposed, accepted, replaced or rejected";

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "proposed" => Some(Self::Proposed),
            "accepted" => Some(Self::Accepted),
            "replaced" => Some(Self::Replaced),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }

    pub fn is_in_force(self) -> bool {
        matches!(self, Self::Proposed | Self::Accepted)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Replaced => "replaced",
            Self::Rejected => "rejected",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Stated,
    Observed,
    Inferred,
}

impl Origin {
    pub const CHOICES: &str = "stated, observed or inferred";

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "stated" => Some(Self::Stated),
            "observed" => Some(Self::Observed),
            "inferred" => Some(Self::Inferred),
            _ => None,
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stated => "stated",
            Self::Observed => "observed",
            Self::Inferred => "inferred",
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecisionText {
    pub decision: String,
    pub why: String,
    pub check: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub id: DecisionId,
    pub title: String,
    pub status: Status,
    pub scope: ScopeId,
    pub origin: Origin,
    pub date: Day,
    pub amended: Option<Day>,
    pub replaces: Vec<DecisionId>,
    pub text: DecisionText,
}

impl Decision {
    pub fn is_in_force(&self) -> bool {
        self.status.is_in_force()
    }

    pub fn is_accepted(&self) -> bool {
        self.status == Status::Accepted
    }

    pub fn lists_as_replaced(&self, other: &DecisionId) -> bool {
        self.id != *other && self.replaces.contains(other)
    }

    pub fn is_replacing(&self, other: &DecisionId) -> bool {
        self.is_accepted() && self.lists_as_replaced(other)
    }

    pub fn is_proposing_to_replace(&self, other: &DecisionId) -> bool {
        self.status == Status::Proposed && self.lists_as_replaced(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposed_or_accepted_decision_is_in_force() {
        assert!(Status::Proposed.is_in_force());
        assert!(Status::Accepted.is_in_force());
        assert!(!Status::Replaced.is_in_force());
        assert!(!Status::Rejected.is_in_force());
    }

    fn listing(status: Status, replaces: &str) -> Decision {
        Decision {
            id: DecisionId::parse("D-0002").unwrap(),
            title: "Later".to_string(),
            status,
            scope: ScopeId::parse("billing").unwrap(),
            origin: Origin::Stated,
            date: Day::parse("2026-12-21").unwrap(),
            amended: None,
            replaces: vec![DecisionId::parse(replaces).unwrap()],
            text: DecisionText::default(),
        }
    }

    #[test]
    fn a_decision_replaces_what_it_lists_only_once_accepted() {
        let earlier = DecisionId::parse("D-0001").unwrap();
        let accepted = listing(Status::Accepted, "D-0001");
        assert!(accepted.is_replacing(&earlier));
        assert!(!accepted.is_proposing_to_replace(&earlier));
        let proposed = listing(Status::Proposed, "D-0001");
        assert!(!proposed.is_replacing(&earlier));
        assert!(proposed.is_proposing_to_replace(&earlier));
        for status in [Status::Rejected, Status::Replaced] {
            let listed = listing(status, "D-0001");
            assert!(!listed.is_replacing(&earlier), "{status}");
            assert!(!listed.is_proposing_to_replace(&earlier), "{status}");
        }
        let other = DecisionId::parse("D-0003").unwrap();
        assert!(!accepted.is_replacing(&other));
        let itself = listing(Status::Accepted, "D-0002");
        assert!(!itself.is_replacing(&itself.id));
    }

    #[test]
    fn a_status_reads_back_as_it_is_written() {
        for text in ["proposed", "accepted", "replaced", "rejected"] {
            assert_eq!(
                Status::parse(text).map(|status| status.to_string()),
                Some(text.to_string())
            );
        }
        assert_eq!(Status::parse("done"), None);
    }

    #[test]
    fn an_origin_reads_back_as_it_is_written() {
        for text in ["stated", "observed", "inferred"] {
            assert_eq!(
                Origin::parse(text).map(|origin| origin.to_string()),
                Some(text.to_string())
            );
        }
    }
}
