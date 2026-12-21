use std::collections::BTreeSet;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Decision, DecisionId, Knowledge, RepositoryPath, ScopeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessIdKind {
    Session,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAHarnessId {
    Empty(HarnessIdKind),
    TooLong(HarnessIdKind, usize),
    ForbiddenCharacter(HarnessIdKind, char),
}

pub const LONGEST_HARNESS_ID: usize = 128;

fn safe_harness_id(text: &str, kind: HarnessIdKind) -> Result<String, NotAHarnessId> {
    if text.is_empty() {
        return Err(NotAHarnessId::Empty(kind));
    }
    if text.len() > LONGEST_HARNESS_ID {
        return Err(NotAHarnessId::TooLong(kind, text.len()));
    }
    match text
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == '-' || *c == '_'))
    {
        Some(forbidden) => Err(NotAHarnessId::ForbiddenCharacter(kind, forbidden)),
        None => Ok(text.to_string()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(String);

impl SessionId {
    pub fn parse(text: &str) -> Result<Self, NotAHarnessId> {
        safe_harness_id(text, HarnessIdKind::Session).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AgentId(String);

impl AgentId {
    pub fn parse(text: &str) -> Result<Self, NotAHarnessId> {
        safe_harness_id(text, HarnessIdKind::Agent).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Recipient {
    pub session: SessionId,
    pub agent: Option<AgentId>,
}

impl Recipient {
    pub fn main_agent_of(session: SessionId) -> Self {
        Self {
            session,
            agent: None,
        }
    }

    pub fn subagent(session: SessionId, agent: AgentId) -> Self {
        Self {
            session,
            agent: Some(agent),
        }
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for HarnessIdKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Session => "session",
            Self::Agent => "agent",
        })
    }
}

impl fmt::Display for NotAHarnessId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty(kind) => write!(f, "the {kind} id is empty"),
            Self::TooLong(kind, length) => write!(
                f,
                "the {kind} id is {length} bytes long, and soroe keeps at most {LONGEST_HARNESS_ID}"
            ),
            Self::ForbiddenCharacter(kind, c) => write!(
                f,
                "the {kind} id holds {c:?}, and soroe keeps only ASCII letters, digits, `-` and `_`"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredDecision {
    pub scope: ScopeId,
    pub decision: Decision,
    pub proposed_replacements: Vec<DecisionId>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    InFull,
    ReferenceOnlyAsItNeverFits,
    AnnouncedForLater,
}

impl Form {
    pub fn counts_as_given(self) -> bool {
        match self {
            Self::InFull | Self::ReferenceOnlyAsItNeverFits => true,
            Self::AnnouncedForLater => false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    forms: Vec<(DecisionId, Form)>,
}

impl Shown {
    pub fn nothing() -> Self {
        Self::default()
    }

    pub fn note(&mut self, decision: &DecisionId, form: Form) {
        self.forms.push((decision.clone(), form));
    }

    pub fn forms(&self) -> impl Iterator<Item = (&DecisionId, Form)> {
        self.forms.iter().map(|(decision, form)| (decision, *form))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GivenDecision {
    pub id: DecisionId,
    fingerprint: u64,
}

impl GivenDecision {
    pub fn of(decision: &Decision) -> Self {
        let mut hasher = DefaultHasher::new();
        (
            &decision.title,
            decision.status.to_string(),
            &decision.text.decision,
        )
            .hash(&mut hasher);
        Self {
            id: decision.id.clone(),
            fingerprint: hasher.finish(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (id, fingerprint) = text.split_once(' ')?;
        Some(Self {
            id: DecisionId::parse(id)?,
            fingerprint: u64::from_str_radix(fingerprint, 16).ok()?,
        })
    }
}

impl fmt::Display for GivenDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:016x}", self.id.as_str(), self.fingerprint)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeliveryRecord {
    given: BTreeSet<GivenDecision>,
    problems_reported: bool,
}

impl DeliveryRecord {
    pub fn recalled(
        given: impl IntoIterator<Item = GivenDecision>,
        problems_reported: bool,
    ) -> Self {
        Self {
            given: given.into_iter().collect(),
            problems_reported,
        }
    }

    pub fn given(&self) -> impl Iterator<Item = &GivenDecision> {
        self.given.iter()
    }

    pub fn has_reported_problems(&self) -> bool {
        self.problems_reported
    }

    pub fn pending(&self, knowledge: &Knowledge, path: &RepositoryPath) -> Delivery {
        let context = knowledge.context_of(path);
        let mut decisions: Vec<DeliveredDecision> = Vec::new();
        let mut given_earlier: Vec<DecisionId> = Vec::new();
        let mut seen = BTreeSet::new();
        for in_context in &context.scopes {
            for decision in &in_context.decisions {
                if !seen.insert(decision.id.clone()) {
                    continue;
                }
                if self.given.contains(&GivenDecision::of(decision)) {
                    given_earlier.push(decision.id.clone());
                } else {
                    decisions.push(DeliveredDecision {
                        scope: in_context.scope.id.clone(),
                        decision: decision.clone(),
                        proposed_replacements: knowledge
                            .decisions_proposing_to_replace(&decision.id)
                            .into_iter()
                            .map(|later| later.id.clone())
                            .collect(),
                    });
                }
            }
        }
        Delivery {
            path: context.path,
            decisions,
            given_earlier,
        }
    }

    pub fn knowledge_answered(&mut self) {
        self.problems_reported = false;
    }

    pub fn receive(&mut self, delivery: &Delivery, shown: &Shown) {
        let given: BTreeSet<&DecisionId> = shown
            .forms()
            .filter(|(_, form)| form.counts_as_given())
            .map(|(decision, _)| decision)
            .collect();
        for delivered in &delivery.decisions {
            let id = &delivered.decision.id;
            if given.contains(id) {
                self.given.retain(|earlier| earlier.id != *id);
                self.given.insert(GivenDecision::of(&delivered.decision));
            }
        }
    }

    pub fn report_problems(&mut self) -> bool {
        !std::mem::replace(&mut self.problems_reported, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AtLeastOne, Day, DecisionText, Origin, PathPattern, Scope, Status};

    fn scope(id: &str, pattern: &str, inherits: Option<&str>) -> Scope {
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: id.to_string(),
            owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                .unwrap(),
            paths: AtLeastOne::from_vec(vec![PathPattern::parse(pattern).unwrap()]).unwrap(),
            inherits: inherits.map(|parent| ScopeId::parse(parent).unwrap()),
        }
    }

    fn decision(id: &str, scope: &str, status: Status, replaces: &[&str]) -> Decision {
        Decision {
            id: DecisionId::parse(id).unwrap(),
            title: format!("Title of {id}"),
            status,
            scope: ScopeId::parse(scope).unwrap(),
            origin: Origin::Inferred,
            date: Day::parse("2026-12-21").unwrap(),
            amended: None,
            replaces: replaces
                .iter()
                .map(|replaced| DecisionId::parse(replaced).unwrap())
                .collect(),
            text: DecisionText::default(),
        }
    }

    fn knowledge() -> Knowledge {
        let mut knowledge = Knowledge::default();
        knowledge
            .add_scope(scope("cross-cutting", "**", None))
            .unwrap();
        knowledge
            .add_scope(scope("billing", "src/billing/**", Some("cross-cutting")))
            .unwrap();
        for (id, scope) in [
            ("D-0001", "cross-cutting"),
            ("D-0002", "cross-cutting"),
            ("D-0003", "billing"),
        ] {
            knowledge
                .add_decision(decision(id, scope, Status::Accepted, &[]))
                .unwrap();
        }
        knowledge
    }

    fn path(text: &str) -> RepositoryPath {
        RepositoryPath::parse(text).unwrap()
    }

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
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

    fn all_in_full(delivery: &Delivery) -> Shown {
        let mut shown = Shown::nothing();
        for delivered in &delivery.decisions {
            shown.note(&delivered.decision.id, Form::InFull);
        }
        shown
    }

    #[test]
    fn a_new_recipient_is_offered_every_decision_in_force_in_the_order_of_the_context() {
        let record = DeliveryRecord::default();
        let delivery = record.pending(&knowledge(), &path("src/billing/a.rs"));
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
    fn offering_a_delivery_records_nothing() {
        let record = DeliveryRecord::default();
        record.pending(&knowledge(), &path("src/a.rs"));
        assert_eq!(record, DeliveryRecord::default());
    }

    #[test]
    fn a_decision_shown_in_full_is_given_once() {
        let mut record = DeliveryRecord::default();
        let delivery = record.pending(&knowledge(), &path("src/a.rs"));
        record.receive(&delivery, &all_in_full(&delivery));
        let again = record.pending(&knowledge(), &path("src/a.rs"));
        assert!(again.brings_nothing_new());
        assert_eq!(earlier(&again), ["D-0001", "D-0002"]);
    }

    #[test]
    fn a_decision_whose_rule_title_or_status_changed_is_offered_again() {
        let first = decision("D-0001", "cross-cutting", Status::Proposed, &[]);
        let mut amended = first.clone();
        amended.text.decision = "Another rule.".to_string();
        let mut renamed = first.clone();
        renamed.title = "Another title".to_string();
        let mut accepted = first.clone();
        accepted.status = Status::Accepted;
        let mut explained = first.clone();
        explained.text.why = "Another reason.".to_string();
        let given = GivenDecision::of(&first);
        for changed in [amended, renamed, accepted] {
            assert_ne!(GivenDecision::of(&changed), given);
        }
        assert_eq!(GivenDecision::of(&explained), given);
        assert_eq!(GivenDecision::parse(&given.to_string()), Some(given));
    }

    #[test]
    fn a_decision_announced_for_later_is_offered_again() {
        let mut record = DeliveryRecord::default();
        let delivery = record.pending(&knowledge(), &path("src/billing/a.rs"));
        let mut shown = Shown::nothing();
        shown.note(&id("D-0003"), Form::InFull);
        shown.note(&id("D-0001"), Form::ReferenceOnlyAsItNeverFits);
        shown.note(&id("D-0002"), Form::AnnouncedForLater);
        record.receive(&delivery, &shown);
        let given: Vec<&str> = record.given().map(|given| given.id.as_str()).collect();
        assert_eq!(given, ["D-0001", "D-0003"]);
        let next = record.pending(&knowledge(), &path("src/billing/a.rs"));
        assert_eq!(ids(&next), [("cross-cutting", "D-0002")]);
        assert_eq!(earlier(&next), ["D-0003", "D-0001"]);
    }

    #[test]
    fn a_decision_never_shown_is_not_given() {
        let mut record = DeliveryRecord::default();
        let delivery = record.pending(&knowledge(), &path("src/a.rs"));
        record.receive(&delivery, &Shown::nothing());
        assert_eq!(record, DeliveryRecord::default());
    }

    #[test]
    fn only_what_the_delivery_offered_can_be_given() {
        let mut record = DeliveryRecord::default();
        let delivery = record.pending(&knowledge(), &path("src/a.rs"));
        let mut shown = all_in_full(&delivery);
        shown.note(&id("D-0003"), Form::InFull);
        record.receive(&delivery, &shown);
        let given: Vec<&str> = record.given().map(|given| given.id.as_str()).collect();
        assert_eq!(given, ["D-0001", "D-0002"]);
    }

    #[test]
    fn what_counts_as_given_is_what_was_shown() {
        assert!(Form::InFull.counts_as_given());
        assert!(Form::ReferenceOnlyAsItNeverFits.counts_as_given());
        assert!(!Form::AnnouncedForLater.counts_as_given());
    }

    #[test]
    fn a_file_in_another_scope_offers_only_the_decisions_not_given_yet() {
        let mut record = DeliveryRecord::default();
        let first = record.pending(&knowledge(), &path("docs/a.md"));
        record.receive(&first, &all_in_full(&first));
        let delivery = record.pending(&knowledge(), &path("src/billing/a.rs"));
        assert_eq!(ids(&delivery), [("billing", "D-0003")]);
        assert_eq!(earlier(&delivery), ["D-0001", "D-0002"]);
    }

    #[test]
    fn a_decision_that_a_proposed_one_would_replace_says_so() {
        let mut knowledge = knowledge();
        knowledge
            .add_decision(decision("D-0004", "billing", Status::Proposed, &["D-0001"]))
            .unwrap();
        knowledge
            .add_decision(decision("D-0005", "billing", Status::Accepted, &["D-0002"]))
            .unwrap();
        let delivery = DeliveryRecord::default().pending(&knowledge, &path("src/a.rs"));
        let replacements: Vec<(&str, Vec<&str>)> = delivery
            .decisions
            .iter()
            .map(|delivered| {
                (
                    delivered.decision.id.as_str(),
                    delivered
                        .proposed_replacements
                        .iter()
                        .map(DecisionId::as_str)
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            replacements,
            [("D-0001", vec!["D-0004"]), ("D-0002", Vec::new())]
        );
    }

    #[test]
    fn a_path_in_no_scope_brings_nothing() {
        let mut knowledge = Knowledge::default();
        knowledge
            .add_scope(scope("billing", "src/billing/**", None))
            .unwrap();
        let delivery = DeliveryRecord::default().pending(&knowledge, &path("Cargo.toml"));
        assert!(delivery.brings_nothing_new());
    }

    #[test]
    fn problems_are_reported_once_until_the_knowledge_answers_again() {
        let mut record = DeliveryRecord::default();
        assert!(record.report_problems());
        assert!(!record.report_problems());
        assert!(record.has_reported_problems());
        record.knowledge_answered();
        assert!(!record.has_reported_problems());
        assert!(record.report_problems());
    }

    #[test]
    fn a_recalled_record_remembers_what_it_was_given() {
        let known = knowledge();
        let given = known.decision(&id("D-0001")).map(GivenDecision::of);
        let record = DeliveryRecord::recalled(given, true);
        assert!(record.has_reported_problems());
        let delivery = record.pending(&knowledge(), &path("src/a.rs"));
        assert_eq!(ids(&delivery), [("cross-cutting", "D-0002")]);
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
        assert_eq!(
            SessionId::parse(""),
            Err(NotAHarnessId::Empty(HarnessIdKind::Session))
        );
        assert_eq!(
            SessionId::parse(&"a".repeat(129)),
            Err(NotAHarnessId::TooLong(HarnessIdKind::Session, 129))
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
                Err(NotAHarnessId::ForbiddenCharacter(
                    HarnessIdKind::Session,
                    forbidden
                )),
                "{hostile:?}"
            );
        }
    }

    #[test]
    fn an_agent_id_is_held_to_the_same_rule_as_a_session_id() {
        assert_eq!(
            AgentId::parse("agent-abc123").map(|id| id.to_string()),
            Ok("agent-abc123".to_string())
        );
        assert!(AgentId::parse(&"a".repeat(128)).is_ok());
        assert_eq!(
            AgentId::parse(&"a".repeat(129)),
            Err(NotAHarnessId::TooLong(HarnessIdKind::Agent, 129))
        );
        assert_eq!(
            AgentId::parse(""),
            Err(NotAHarnessId::Empty(HarnessIdKind::Agent))
        );
        for hostile in ["..", "a/b", "../x", "a.b", "a b", "a\nb"] {
            assert!(AgentId::parse(hostile).is_err(), "{hostile:?}");
        }
    }

    #[test]
    fn a_recipient_is_the_main_agent_or_a_subagent_of_a_session() {
        let session = SessionId::parse("s1").unwrap();
        let main = Recipient::main_agent_of(session.clone());
        let sub = Recipient::subagent(session, AgentId::parse("a1").unwrap());
        assert_eq!(main.agent, None);
        assert_ne!(main, sub);
        assert_eq!(main.session, sub.session);
    }

    #[test]
    fn a_refused_id_says_what_is_kept() {
        assert_eq!(
            NotAHarnessId::ForbiddenCharacter(HarnessIdKind::Session, '/').to_string(),
            "the session id holds '/', and soroe keeps only ASCII letters, digits, `-` and `_`"
        );
        assert_eq!(
            NotAHarnessId::Empty(HarnessIdKind::Agent).to_string(),
            "the agent id is empty"
        );
    }
}
