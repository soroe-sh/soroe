use std::collections::BTreeSet;
use std::fmt;

use super::{Context, Decision, DecisionId, RepositoryPath, ScopeId};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotASessionId {
    Empty,
    TooLong(usize),
    ForbiddenCharacter(char),
}

impl SessionId {
    pub const LONGEST: usize = 128;

    pub fn parse(text: &str) -> Result<Self, NotASessionId> {
        if text.is_empty() {
            return Err(NotASessionId::Empty);
        }
        if text.len() > Self::LONGEST {
            return Err(NotASessionId::TooLong(text.len()));
        }
        match text.chars().find(|c| !Self::allows(*c)) {
            Some(forbidden) => Err(NotASessionId::ForbiddenCharacter(forbidden)),
            None => Ok(Self(text.to_string())),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn allows(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '-' || c == '_'
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for NotASessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the session id is empty"),
            Self::TooLong(length) => write!(
                f,
                "the session id is {length} bytes long, and soroe keeps at most {}",
                SessionId::LONGEST
            ),
            Self::ForbiddenCharacter(c) => write!(
                f,
                "the session id holds {c:?}, and soroe keeps only ASCII letters, digits, `-` and `_`"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredDecision {
    pub scope: ScopeId,
    pub decision: Decision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub path: RepositoryPath,
    pub decisions: Vec<DeliveredDecision>,
    pub given_earlier: Vec<DecisionId>,
}

impl Delivery {
    pub fn brings_nothing_new(&self) -> bool {
        self.decisions.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeliveryRecord {
    given: BTreeSet<DecisionId>,
    problems_reported: bool,
}

impl DeliveryRecord {
    pub fn recalled(given: impl IntoIterator<Item = DecisionId>, problems_reported: bool) -> Self {
        Self {
            given: given.into_iter().collect(),
            problems_reported,
        }
    }

    pub fn given(&self) -> impl Iterator<Item = &DecisionId> {
        self.given.iter()
    }

    pub fn has_reported_problems(&self) -> bool {
        self.problems_reported
    }

    pub fn hand_over(&mut self, context: &Context) -> Delivery {
        self.problems_reported = false;
        let mut decisions = Vec::new();
        let mut given_earlier = Vec::new();
        for in_context in &context.scopes {
            for decision in &in_context.decisions {
                if self.given.insert(decision.id.clone()) {
                    decisions.push(DeliveredDecision {
                        scope: in_context.scope.id.clone(),
                        decision: decision.clone(),
                    });
                } else if !given_earlier.contains(&decision.id)
                    && !decisions
                        .iter()
                        .any(|delivered: &DeliveredDecision| delivered.decision.id == decision.id)
                {
                    given_earlier.push(decision.id.clone());
                }
            }
        }
        Delivery {
            path: context.path.clone(),
            decisions,
            given_earlier,
        }
    }

    pub fn report_problems(&mut self) -> bool {
        !std::mem::replace(&mut self.problems_reported, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        AtLeastOne, ContextScope, Day, DecisionText, Origin, PathPattern, Scope, Status,
    };

    fn scope(id: &str) -> Scope {
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: id.to_string(),
            owners: AtLeastOne::from_vec(vec!["ana".to_string()]).unwrap(),
            paths: AtLeastOne::from_vec(vec![PathPattern::parse("**").unwrap()]).unwrap(),
            inherits: None,
        }
    }

    fn decision(id: &str, scope: &str) -> Decision {
        Decision {
            id: DecisionId::parse(id).unwrap(),
            title: format!("Title of {id}"),
            status: Status::Proposed,
            scope: ScopeId::parse(scope).unwrap(),
            origin: Origin::Inferred,
            date: Day::parse("2026-12-21").unwrap(),
            replaces: Vec::new(),
            text: DecisionText::default(),
        }
    }

    fn context(path: &str, scopes: &[(&str, &[&str])]) -> Context {
        Context {
            path: RepositoryPath::parse(path).unwrap(),
            scopes: scopes
                .iter()
                .map(|(id, decisions)| ContextScope {
                    scope: scope(id),
                    decisions: decisions.iter().map(|d| decision(d, id)).collect(),
                })
                .collect(),
        }
    }

    fn ids(delivery: &Delivery) -> Vec<(&str, &str)> {
        delivery
            .decisions
            .iter()
            .map(|delivered| (delivered.scope.as_str(), delivered.decision.id.as_str()))
            .collect()
    }

    fn earlier(delivery: &Delivery) -> Vec<&str> {
        delivery
            .given_earlier
            .iter()
            .map(DecisionId::as_str)
            .collect()
    }

    #[test]
    fn a_new_session_is_given_every_decision_in_force_in_the_order_of_the_context() {
        let mut record = DeliveryRecord::default();
        let delivery = record.hand_over(&context(
            "src/billing/a.rs",
            &[
                ("billing", &["D-0003"]),
                ("cross-cutting", &["D-0001", "D-0002"]),
            ],
        ));
        assert_eq!(
            ids(&delivery),
            [
                ("billing", "D-0003"),
                ("cross-cutting", "D-0001"),
                ("cross-cutting", "D-0002")
            ]
        );
        assert!(delivery.given_earlier.is_empty());
        assert_eq!(delivery.path.as_str(), "src/billing/a.rs");
    }

    #[test]
    fn a_decision_is_given_once_per_session() {
        let mut record = DeliveryRecord::default();
        let edited = context("src/a.rs", &[("cross-cutting", &["D-0001"])]);
        record.hand_over(&edited);
        let again = record.hand_over(&edited);
        assert!(again.brings_nothing_new());
        assert_eq!(earlier(&again), ["D-0001"]);
    }

    #[test]
    fn a_file_in_another_scope_brings_only_the_decisions_not_given_yet() {
        let mut record = DeliveryRecord::default();
        record.hand_over(&context("docs/a.md", &[("cross-cutting", &["D-0001"])]));
        let delivery = record.hand_over(&context(
            "src/billing/a.rs",
            &[("billing", &["D-0003"]), ("cross-cutting", &["D-0001"])],
        ));
        assert_eq!(ids(&delivery), [("billing", "D-0003")]);
        assert_eq!(earlier(&delivery), ["D-0001"]);
        let given: Vec<&str> = record.given().map(DecisionId::as_str).collect();
        assert_eq!(given, ["D-0001", "D-0003"]);
    }

    #[test]
    fn a_decision_listed_under_two_scopes_is_given_once() {
        let mut record = DeliveryRecord::default();
        let delivery = record.hand_over(&context(
            "a.rs",
            &[("narrow", &["D-0001"]), ("broad", &["D-0001"])],
        ));
        assert_eq!(ids(&delivery), [("narrow", "D-0001")]);
        assert!(delivery.given_earlier.is_empty());
    }

    #[test]
    fn a_path_in_no_scope_brings_nothing() {
        let mut record = DeliveryRecord::default();
        let delivery = record.hand_over(&context("Cargo.toml", &[]));
        assert!(delivery.brings_nothing_new());
        assert_eq!(record, DeliveryRecord::default());
    }

    #[test]
    fn problems_are_reported_once_until_the_knowledge_answers_again() {
        let mut record = DeliveryRecord::default();
        assert!(record.report_problems());
        assert!(!record.report_problems());
        assert!(record.has_reported_problems());
        record.hand_over(&context("a.rs", &[]));
        assert!(!record.has_reported_problems());
        assert!(record.report_problems());
    }

    #[test]
    fn a_recalled_record_remembers_what_it_was_given() {
        let mut record = DeliveryRecord::recalled([DecisionId::parse("D-0001").unwrap()], true);
        assert!(record.has_reported_problems());
        let delivery = record.hand_over(&context("a.rs", &[("s", &["D-0001", "D-0002"])]));
        assert_eq!(ids(&delivery), [("s", "D-0002")]);
    }

    #[test]
    fn a_session_id_is_short_and_made_of_safe_characters() {
        assert_eq!(
            SessionId::parse("6f1c2b0e-3d4a-4b8e-9c1d-2a7e5f0b9d31").map(|id| id.to_string()),
            Ok("6f1c2b0e-3d4a-4b8e-9c1d-2a7e5f0b9d31".to_string())
        );
        assert_eq!(
            SessionId::parse("abc_123").map(|id| id.to_string()),
            Ok("abc_123".to_string())
        );
        assert_eq!(SessionId::parse(""), Err(NotASessionId::Empty));
        assert_eq!(
            SessionId::parse(&"a".repeat(129)),
            Err(NotASessionId::TooLong(129))
        );
        assert!(SessionId::parse(&"a".repeat(128)).is_ok());
        for (hostile, forbidden) in [
            ("..", '.'),
            (".", '.'),
            ("../../etc/passwd", '.'),
            ("a/b", '/'),
            ("a\\b", '\\'),
            ("a b", ' '),
            ("a\0b", '\0'),
            ("é", 'é'),
        ] {
            assert_eq!(
                SessionId::parse(hostile),
                Err(NotASessionId::ForbiddenCharacter(forbidden)),
                "{hostile:?}"
            );
        }
    }

    #[test]
    fn a_refused_session_id_says_what_is_kept() {
        assert_eq!(
            NotASessionId::ForbiddenCharacter('/').to_string(),
            "the session id holds '/', and soroe keeps only ASCII letters, digits, `-` and `_`"
        );
    }
}
