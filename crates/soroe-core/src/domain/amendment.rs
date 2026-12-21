use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;

use super::{Day, Decision, DecisionId, Description, Gate, GateId, Knowledge, Proof};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision(String);

impl Revision {
    pub fn parse(text: &str) -> Option<Self> {
        let is_one_word = !text.is_empty()
            && !text.starts_with('-')
            && !text
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || c == ':');
        is_one_word.then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedDecision {
    pub id: DecisionId,
    pub date: Day,
    pub amended: Option<Day>,
    pub rule: String,
}

impl RecordedDecision {
    fn last_dated(&self) -> &Day {
        self.amended.as_ref().unwrap_or(&self.date)
    }

    fn states_the_rule_of(&self, other: &Self) -> bool {
        same_words(&self.rule, &other.rule)
    }
}

fn same_words(one: &str, other: &str) -> bool {
    let words = |text: &str| text.split_whitespace().collect::<Vec<&str>>().join(" ");
    words(one) == words(other)
}

impl From<&Decision> for RecordedDecision {
    fn from(decision: &Decision) -> Self {
        Self {
            id: decision.id.clone(),
            date: decision.date.clone(),
            amended: decision.amended.clone(),
            rule: decision.text.decision.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedDecisions(BTreeMap<DecisionId, RecordedDecision>);

impl RecordedDecisions {
    pub fn add(&mut self, decision: RecordedDecision) -> Result<(), DecisionId> {
        match self.0.entry(decision.id.clone()) {
            Entry::Occupied(known) => Err(known.key().clone()),
            Entry::Vacant(free) => {
                free.insert(decision);
                Ok(())
            }
        }
    }

    pub fn of(&self, id: &DecisionId) -> Option<&RecordedDecision> {
        self.0.get(id)
    }

    fn iter(&self) -> impl Iterator<Item = &RecordedDecision> {
        self.0.values()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedGate {
    pub id: GateId,
    pub enforces: Vec<DecisionId>,
    pub proven: Proof,
    pub written_proof: String,
}

impl RecordedGate {
    fn states_the_proof_of(&self, other: &Self) -> bool {
        self.proven == other.proven && same_words(&self.written_proof, &other.written_proof)
    }
}

impl From<&Gate> for RecordedGate {
    fn from(gate: &Gate) -> Self {
        Self {
            id: gate.id.clone(),
            enforces: gate.enforces.as_slice().to_vec(),
            proven: gate.proven.clone(),
            written_proof: gate.written_proof.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedGates(BTreeMap<GateId, RecordedGate>);

impl RecordedGates {
    pub fn add(&mut self, gate: RecordedGate) -> Result<(), GateId> {
        match self.0.entry(gate.id.clone()) {
            Entry::Occupied(known) => Err(known.key().clone()),
            Entry::Vacant(free) => {
                free.insert(gate);
                Ok(())
            }
        }
    }

    pub fn of(&self, id: &GateId) -> Option<&RecordedGate> {
        self.0.get(id)
    }

    fn enforcing(&self, id: &DecisionId) -> impl Iterator<Item = &RecordedGate> + use<'_> {
        let id = id.clone();
        self.0
            .values()
            .filter(move |gate| gate.enforces.contains(&id))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedKnowledge {
    pub decisions: RecordedDecisions,
    pub gates: RecordedGates,
}

impl From<&Knowledge> for RecordedKnowledge {
    fn from(knowledge: &Knowledge) -> Self {
        Self {
            decisions: RecordedDecisions(
                knowledge
                    .decisions()
                    .map(|decision| (decision.id.clone(), RecordedDecision::from(decision)))
                    .collect(),
            ),
            gates: RecordedGates(
                knowledge
                    .gates()
                    .map(|gate| (gate.id.clone(), RecordedGate::from(gate)))
                    .collect(),
            ),
        }
    }
}

pub struct Change<'a> {
    pub main: &'a RecordedKnowledge,
    pub base: &'a RecordedKnowledge,
    pub head: &'a RecordedKnowledge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amendment<'a> {
    pub on_main: &'a RecordedDecision,
    pub before: &'a RecordedDecision,
    pub after: &'a RecordedDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmendmentRefusal {
    Undated,
    DatedAsOnMain(Day),
    DatedBeforeTheWordingItChanges { amended: Day, earlier: Day },
    Unnamed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofKeptFrom {
    Main,
    Base,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofNotRenewed<'a> {
    pub gate: &'a RecordedGate,
    pub kept_from: ProofKeptFrom,
}

impl<'a> Change<'a> {
    pub fn amendments(&self) -> Vec<Amendment<'a>> {
        self.head
            .decisions
            .iter()
            .filter_map(|after| {
                let on_main = self.main.decisions.of(&after.id)?;
                let before = self.base.decisions.of(&after.id).unwrap_or(on_main);
                let changes_the_rule =
                    !after.states_the_rule_of(on_main) && !after.states_the_rule_of(before);
                changes_the_rule.then_some(Amendment {
                    on_main,
                    before,
                    after,
                })
            })
            .collect()
    }

    pub fn removed_from_main(&self) -> Vec<&'a RecordedDecision> {
        self.main
            .decisions
            .iter()
            .filter(|on_main| {
                self.base.decisions.of(&on_main.id).is_some()
                    && self.head.decisions.of(&on_main.id).is_none()
            })
            .collect()
    }

    pub fn proofs_not_renewed(&self, amendment: &Amendment<'_>) -> Vec<ProofNotRenewed<'a>> {
        self.head
            .gates
            .enforcing(amendment.id())
            .filter_map(|gate| {
                let kept_from = self.proof_kept_from(gate)?;
                Some(ProofNotRenewed { gate, kept_from })
            })
            .collect()
    }

    fn proof_kept_from(&self, gate: &RecordedGate) -> Option<ProofKeptFrom> {
        let kept_at = |knowledge: &RecordedKnowledge| {
            knowledge
                .gates
                .of(&gate.id)
                .is_some_and(|earlier| gate.states_the_proof_of(earlier))
        };
        if kept_at(self.main) {
            Some(ProofKeptFrom::Main)
        } else if kept_at(self.base) {
            Some(ProofKeptFrom::Base)
        } else {
            None
        }
    }
}

impl Amendment<'_> {
    pub fn id(&self) -> &DecisionId {
        &self.after.id
    }

    pub fn refusals(&self, description: &Description) -> Vec<AmendmentRefusal> {
        let mut refusals = Vec::new();
        match &self.after.amended {
            None => refusals.push(AmendmentRefusal::Undated),
            Some(amended) if self.on_main.amended.as_ref() == Some(amended) => {
                refusals.push(AmendmentRefusal::DatedAsOnMain(amended.clone()));
            }
            Some(amended) if amended < self.before.last_dated() => {
                refusals.push(AmendmentRefusal::DatedBeforeTheWordingItChanges {
                    amended: amended.clone(),
                    earlier: self.before.last_dated().clone(),
                });
            }
            Some(_) => {}
        }
        if !description.names_as_amended(self.id()) {
            refusals.push(AmendmentRefusal::Unnamed);
        }
        refusals
    }
}

impl AmendmentRefusal {
    pub fn message(&self, id: &DecisionId, base: &Revision) -> String {
        let amended = format!(
            "{id} is on the main branch and its `## Decision` section differs from the one at {base}, so this change amends it"
        );
        match self {
            Self::Undated => {
                format!("{amended}: record the day of the amendment in an `amended` key (D-0042)")
            }
            Self::DatedAsOnMain(day) => format!(
                "{amended}, but `amended` still says {day}, as on the main branch: record the day of this amendment (D-0042)"
            ),
            Self::DatedBeforeTheWordingItChanges { amended, earlier } => format!(
                "`amended` is {amended}, earlier than {earlier}, the last day {id} was dated at {base}: an amendment cannot come before the wording it changes (D-0042)"
            ),
            Self::Unnamed => format!(
                "{amended}, but the pull request description does not name {id} under `## Decisions amended` (D-0042)"
            ),
        }
    }
}

impl ProofNotRenewed<'_> {
    pub fn message(&self, id: &DecisionId, base: &Revision) -> String {
        let source = match self.kept_from {
            ProofKeptFrom::Main => "the one of the main branch".to_string(),
            ProofKeptFrom::Base => format!("the one at {base}"),
        };
        format!(
            "it enforces {id}, which this change amends, but its `proven` day and its `## Proof` section are those it had before, so its proof is {source}: inject a violation of the amended rule, watch the gate fail, and record that day in `proven` and the violation under `## Proof` (D-0005, D-0042)"
        )
    }
}

pub fn removal_message(id: &DecisionId) -> String {
    format!(
        "{id} is on the main branch, but no decision file at the head has this id: a decision that reached the main branch is never deleted or given another id; amend it in place and keep its id, or keep its file with `status: replaced` and list {id} under `replaces` in the decision that takes over its subject (D-0042)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::WrittenSection;

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
    }

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn recorded(id_text: &str, amended: Option<&str>, rule: &str) -> RecordedDecision {
        RecordedDecision {
            id: id(id_text),
            date: day("2026-12-01"),
            amended: amended.map(day),
            rule: rule.to_string(),
        }
    }

    fn decisions(list: &[RecordedDecision]) -> RecordedKnowledge {
        knowledge(list, &[])
    }

    fn knowledge(decisions: &[RecordedDecision], gates: &[RecordedGate]) -> RecordedKnowledge {
        let mut knowledge = RecordedKnowledge::default();
        for decision in decisions {
            knowledge.decisions.add(decision.clone()).unwrap();
        }
        for gate in gates {
            knowledge.gates.add(gate.clone()).unwrap();
        }
        knowledge
    }

    fn gate(proven: &str, written_proof: &str) -> RecordedGate {
        RecordedGate {
            id: GateId::parse("no-float-money").unwrap(),
            enforces: vec![id("D-0001")],
            proven: Proof::parse(proven).unwrap(),
            written_proof: written_proof.to_string(),
        }
    }

    fn naming(text: &str) -> Description {
        Description::new(vec![WrittenSection::new("Decisions amended", text)])
    }

    fn amended_ids(change: &Change<'_>) -> Vec<String> {
        change
            .amendments()
            .iter()
            .map(|amendment| amendment.id().to_string())
            .collect()
    }

    #[test]
    fn a_revision_is_one_word_that_git_cannot_take_for_an_option() {
        for text in [
            "main",
            "origin/main",
            "HEAD~1",
            "a1b2c3",
            "refs/pull/1/merge",
        ] {
            assert_eq!(
                Revision::parse(text).map(|r| r.to_string()),
                Some(text.to_string())
            );
        }
        for text in ["", "--output=x", "-n", "main branch", "HEAD:docs", "main\n"] {
            assert_eq!(Revision::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn only_a_decision_on_main_whose_rule_changed_is_amended() {
        let main = decisions(&[
            recorded("D-0001", None, "Amounts in cents."),
            recorded("D-0002", None, "Pages by cursor."),
        ]);
        let base = main.clone();
        let head = decisions(&[
            recorded("D-0001", None, "Amounts in mills."),
            recorded("D-0002", None, "Pages   by\ncursor."),
            recorded("D-0003", None, "A new rule."),
        ]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        assert_eq!(amended_ids(&change), ["D-0001"]);
    }

    #[test]
    fn a_decision_not_on_main_is_edited_freely() {
        let main = decisions(&[]);
        let base = decisions(&[recorded("D-0001", None, "First wording.")]);
        let head = decisions(&[recorded("D-0001", None, "Second wording.")]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        assert!(change.amendments().is_empty());
    }

    #[test]
    fn a_decision_missing_at_the_base_is_compared_with_main() {
        let main = decisions(&[recorded("D-0001", None, "Amounts in cents.")]);
        let base = decisions(&[]);
        let same = decisions(&[recorded("D-0001", None, "Amounts in cents.")]);
        let changed = decisions(&[recorded("D-0001", None, "Amounts in mills.")]);
        let unchanged = Change {
            main: &main,
            base: &base,
            head: &same,
        };
        assert!(unchanged.amendments().is_empty());
        let amended = Change {
            main: &main,
            base: &base,
            head: &changed,
        };
        assert_eq!(amended_ids(&amended), ["D-0001"]);
    }

    fn refusals_of(
        main: &RecordedDecision,
        base: &RecordedDecision,
        head: RecordedDecision,
        description: &Description,
    ) -> Vec<AmendmentRefusal> {
        let main = decisions(std::slice::from_ref(main));
        let base = decisions(std::slice::from_ref(base));
        let head = decisions(&[head]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        let amendments = change.amendments();
        assert_eq!(amendments.len(), 1);
        amendments[0].refusals(description)
    }

    #[test]
    fn an_amendment_dated_and_named_is_accepted() {
        let before = recorded("D-0001", None, "Cents.");
        assert!(
            refusals_of(
                &before,
                &before,
                recorded("D-0001", Some("2026-12-21"), "Mills."),
                &naming("D-0001")
            )
            .is_empty()
        );
    }

    #[test]
    fn an_amendment_without_a_day_or_a_name_is_refused_for_both() {
        let before = recorded("D-0001", None, "Cents.");
        assert_eq!(
            refusals_of(
                &before,
                &before,
                recorded("D-0001", None, "Mills."),
                &naming("None.")
            ),
            [AmendmentRefusal::Undated, AmendmentRefusal::Unnamed]
        );
    }

    #[test]
    fn an_amendment_that_keeps_the_day_of_main_is_refused() {
        let before = recorded("D-0001", Some("2026-12-10"), "Cents.");
        assert_eq!(
            refusals_of(
                &before,
                &before,
                recorded("D-0001", Some("2026-12-10"), "Mills."),
                &naming("D-0001")
            ),
            [AmendmentRefusal::DatedAsOnMain(day("2026-12-10"))]
        );
    }

    #[test]
    fn an_amendment_dated_before_the_wording_it_changes_is_refused() {
        let before = recorded("D-0001", Some("2026-12-10"), "Cents.");
        assert_eq!(
            refusals_of(
                &before,
                &before,
                recorded("D-0001", Some("2026-12-09"), "Mills."),
                &naming("D-0001")
            ),
            [AmendmentRefusal::DatedBeforeTheWordingItChanges {
                amended: day("2026-12-09"),
                earlier: day("2026-12-10")
            }]
        );
        let never_amended = recorded("D-0001", None, "Cents.");
        assert_eq!(
            refusals_of(
                &never_amended,
                &never_amended,
                recorded("D-0001", Some("2026-11-30"), "Mills."),
                &naming("D-0001")
            ),
            [AmendmentRefusal::DatedBeforeTheWordingItChanges {
                amended: day("2026-11-30"),
                earlier: day("2026-12-01")
            }]
        );
    }

    #[test]
    fn a_second_amendment_on_the_day_of_one_still_under_review_below_it_is_accepted() {
        let on_main = recorded("D-0001", None, "Cents.");
        let amended_below = recorded("D-0001", Some("2026-12-21"), "Mills.");
        assert!(
            refusals_of(
                &on_main,
                &amended_below,
                recorded("D-0001", Some("2026-12-21"), "Tenths of mills."),
                &naming("D-0001")
            )
            .is_empty()
        );
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        let base = Revision::parse("origin/main").unwrap();
        let d = id("D-0001");
        assert_eq!(
            AmendmentRefusal::Undated.message(&d, &base),
            "D-0001 is on the main branch and its `## Decision` section differs from the one at origin/main, so this change amends it: record the day of the amendment in an `amended` key (D-0042)"
        );
        assert_eq!(
            AmendmentRefusal::Unnamed.message(&d, &base),
            "D-0001 is on the main branch and its `## Decision` section differs from the one at origin/main, so this change amends it, but the pull request description does not name D-0001 under `## Decisions amended` (D-0042)"
        );
    }

    #[test]
    fn a_decision_whose_rule_is_the_one_on_main_is_not_amended_whatever_the_base_says() {
        let main = decisions(&[recorded("D-0001", Some("2026-12-21"), "Mills.")]);
        let stale_base = decisions(&[recorded("D-0001", None, "Cents.")]);
        let head = decisions(&[recorded("D-0001", Some("2026-12-21"), "Mills.")]);
        let change = Change {
            main: &main,
            base: &stale_base,
            head: &head,
        };
        assert!(change.amendments().is_empty());
    }

    #[test]
    fn a_change_stacked_on_an_amendment_amends_only_what_it_changes_again() {
        let main = decisions(&[recorded("D-0001", None, "Cents.")]);
        let lower = decisions(&[recorded("D-0001", Some("2026-12-21"), "Mills.")]);
        let untouched = Change {
            main: &main,
            base: &lower,
            head: &lower,
        };
        assert!(untouched.amendments().is_empty());
        let again = decisions(&[recorded("D-0001", Some("2026-12-21"), "Tenths of mills.")]);
        let amended_again = Change {
            main: &main,
            base: &lower,
            head: &again,
        };
        assert_eq!(amended_ids(&amended_again), ["D-0001"]);
    }

    #[test]
    fn a_decision_of_main_that_the_change_takes_away_is_removed() {
        let main = decisions(&[
            recorded("D-0001", None, "Cents."),
            recorded("D-0002", None, "Cursor."),
        ]);
        let renumbered = decisions(&[
            recorded("D-0002", None, "Cursor."),
            recorded("D-0099", None, "Mills."),
        ]);
        let change = Change {
            main: &main,
            base: &main,
            head: &renumbered,
        };
        let removed: Vec<String> = change
            .removed_from_main()
            .iter()
            .map(|decision| decision.id.to_string())
            .collect();
        assert_eq!(removed, ["D-0001"]);
    }

    #[test]
    fn a_decision_of_main_that_the_base_never_had_is_not_removed_by_the_change() {
        let main = decisions(&[recorded("D-0001", None, "Cents.")]);
        let old_base = decisions(&[]);
        let change = Change {
            main: &main,
            base: &old_base,
            head: &old_base,
        };
        assert!(change.removed_from_main().is_empty());
    }

    fn kept_from(
        main_gate: Option<RecordedGate>,
        base_gate: Option<RecordedGate>,
        head_gate: RecordedGate,
    ) -> Vec<ProofKeptFrom> {
        let cents = recorded("D-0001", None, "Cents.");
        let mills = recorded("D-0001", Some("2026-12-21"), "Mills.");
        let main = knowledge(std::slice::from_ref(&cents), main_gate.as_slice());
        let base = knowledge(std::slice::from_ref(&cents), base_gate.as_slice());
        let head = knowledge(&[mills], &[head_gate]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        let amendments = change.amendments();
        assert_eq!(amendments.len(), 1);
        change
            .proofs_not_renewed(&amendments[0])
            .iter()
            .map(|stale| stale.kept_from)
            .collect()
    }

    #[test]
    fn a_gate_is_proven_again_only_when_this_change_renews_its_day_or_its_proof() {
        let on_main = gate("2026-12-20", "Floats were refused.");
        assert_eq!(
            kept_from(
                Some(on_main.clone()),
                Some(on_main.clone()),
                on_main.clone()
            ),
            [ProofKeptFrom::Main]
        );
        assert_eq!(
            kept_from(
                Some(on_main.clone()),
                Some(on_main.clone()),
                gate("2026-12-20", "Floats   were\nrefused.")
            ),
            [ProofKeptFrom::Main]
        );
        assert!(
            kept_from(
                Some(on_main.clone()),
                Some(on_main.clone()),
                gate("2026-12-21", "Floats were refused.")
            )
            .is_empty()
        );
        assert!(
            kept_from(
                Some(on_main.clone()),
                Some(on_main.clone()),
                gate("2026-12-20", "Mills as floats were refused.")
            )
            .is_empty()
        );
        assert!(kept_from(None, None, on_main).is_empty());
    }

    #[test]
    fn a_proof_renewed_below_in_a_stack_is_not_renewed_by_the_change_above() {
        let on_main = gate("2026-12-20", "Floats were refused.");
        let renewed_below = gate("2026-12-21", "Mills as floats were refused.");
        assert_eq!(
            kept_from(Some(on_main), Some(renewed_below.clone()), renewed_below),
            [ProofKeptFrom::Base]
        );
    }

    #[test]
    fn a_proof_kept_says_where_it_comes_from() {
        let stale = gate("2026-12-20", "Floats were refused.");
        let base = Revision::parse("abc123").unwrap();
        assert_eq!(
            ProofNotRenewed {
                gate: &stale,
                kept_from: ProofKeptFrom::Main
            }
            .message(&id("D-0001"), &base),
            "it enforces D-0001, which this change amends, but its `proven` day and its `## Proof` section are those it had before, so its proof is the one of the main branch: inject a violation of the amended rule, watch the gate fail, and record that day in `proven` and the violation under `## Proof` (D-0005, D-0042)"
        );
        assert!(
            ProofNotRenewed {
                gate: &stale,
                kept_from: ProofKeptFrom::Base
            }
            .message(&id("D-0001"), &base)
            .contains("so its proof is the one at abc123:")
        );
    }
}
