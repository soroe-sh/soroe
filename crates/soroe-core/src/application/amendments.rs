use std::path::PathBuf;

use super::check::sound_knowledge_and_locations;
use super::{DescriptionSource, Finding, KnowledgeSource, Locations, NoAnswer, SourceUnavailable};
use crate::domain::{Change, DecisionId, RecordedKnowledge, Reference, Revision, removal_message};

const LINE_OF_THE_AMENDMENT: &str = "amended";
const LINE_OF_THE_ID: &str = "id";
const LINE_OF_THE_PROOF: &str = "proven";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnowledgeAtRevision {
    pub knowledge: RecordedKnowledge,
    pub locations: Locations,
    pub not_compared: Vec<String>,
}

pub trait KnowledgeHistory {
    fn knowledge_at(&self, revision: &Revision) -> Result<KnowledgeAtRevision, SourceUnavailable>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revisions {
    pub base: Revision,
    pub main: Revision,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AmendmentReview {
    pub amended: Vec<DecisionId>,
    pub refused: Vec<Finding>,
    pub not_compared: Vec<String>,
}

impl AmendmentReview {
    pub fn is_accepted(&self) -> bool {
        self.refused.is_empty()
    }
}

pub fn review_amendments(
    working_tree: &impl KnowledgeSource,
    history: &impl KnowledgeHistory,
    description: &impl DescriptionSource,
    revisions: &Revisions,
) -> Result<AmendmentReview, NoAnswer> {
    let (knowledge, locations) = sound_knowledge_and_locations(working_tree)?;
    let main = history.knowledge_at(&revisions.main)?;
    let base = history.knowledge_at(&revisions.base)?;
    let description = description.read()?;
    let head = RecordedKnowledge::from(&knowledge);
    let change = Change {
        main: &main.knowledge,
        base: &base.knowledge,
        head: &head,
    };
    let mut review = AmendmentReview {
        not_compared: [main.not_compared, base.not_compared].concat(),
        ..AmendmentReview::default()
    };
    for removed in change.removed_from_main() {
        review.refused.push(finding_on(
            &main.locations,
            Reference::Decision(removed.id.clone()),
            LINE_OF_THE_ID,
            removal_message(&removed.id),
        ));
    }
    for amendment in change.amendments() {
        let id = amendment.id();
        review.amended.push(id.clone());
        for refusal in amendment.refusals(&description) {
            review.refused.push(finding_on(
                &locations,
                Reference::Decision(id.clone()),
                LINE_OF_THE_AMENDMENT,
                refusal.message(id, &revisions.base),
            ));
        }
        for stale in change.proofs_not_renewed(&amendment) {
            review.refused.push(finding_on(
                &locations,
                Reference::Gate(stale.gate.id.clone()),
                LINE_OF_THE_PROOF,
                stale.message(id, &revisions.base),
            ));
        }
    }
    Ok(review)
}

fn finding_on(
    locations: &Locations,
    reference: Reference,
    attribute: &str,
    message: String,
) -> Finding {
    match locations.of(&reference) {
        Some(location) => Finding {
            path: location.file().to_path_buf(),
            line: location.line_of(attribute),
            message,
        },
        None => Finding {
            path: PathBuf::from(reference.to_string()),
            line: 1,
            message,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::application::{Location, Reading};
    use crate::domain::{
        AtLeastOne, Day, Decision, DecisionText, Description, Gate, GateId, Origin, PathPattern,
        Proof, RecordedDecision, RecordedGate, Scope, ScopeId, Status, WrittenSection,
    };

    struct WorkingTree(Reading);

    impl KnowledgeSource for WorkingTree {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    struct History(BTreeMap<String, KnowledgeAtRevision>);

    impl KnowledgeHistory for History {
        fn knowledge_at(
            &self,
            revision: &Revision,
        ) -> Result<KnowledgeAtRevision, SourceUnavailable> {
            self.0
                .get(revision.as_str())
                .cloned()
                .ok_or_else(|| SourceUnavailable(format!("`{revision}` is not a revision")))
        }
    }

    struct Text(Description);

    impl DescriptionSource for Text {
        fn read(&self) -> Result<Description, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    const PATH: &str = "docs/decisions/D-0001-amounts-in-mills.md";
    const PATH_ON_MAIN: &str = "docs/decisions/D-0001-amounts-in-cents.md";
    const GATE_PATH: &str = "docs/gates/no-float-money.md";
    const PROOF_ON_MAIN: &str = "Floats were refused.";

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn working_tree(amended: Option<&str>) -> WorkingTree {
        working_tree_with_gate(amended, "2026-12-21")
    }

    fn working_tree_with_gate(amended: Option<&str>, proven: &str) -> WorkingTree {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(Scope {
                id: ScopeId::parse("billing").unwrap(),
                title: "Billing".to_string(),
                owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                    .unwrap(),
                paths: AtLeastOne::from_vec(vec![PathPattern::parse("**").unwrap()]).unwrap(),
                inherits: None,
            })
            .unwrap();
        let id = DecisionId::parse("D-0001").unwrap();
        reading
            .knowledge
            .add_decision(Decision {
                id: id.clone(),
                title: "Amounts in mills".to_string(),
                status: Status::Accepted,
                scope: ScopeId::parse("billing").unwrap(),
                origin: Origin::Stated,
                date: day("2026-12-01"),
                amended: amended.map(day),
                replaces: Vec::new(),
                text: DecisionText {
                    decision: "Amounts are in mills.".to_string(),
                    ..DecisionText::default()
                },
            })
            .unwrap();
        reading.locations.record(
            id.clone().into(),
            Location::new(
                PathBuf::from(PATH),
                BTreeMap::from([("amended".to_string(), 7)]),
            ),
        );
        let gate = GateId::parse("no-float-money").unwrap();
        reading
            .knowledge
            .add_gate(Gate {
                id: gate.clone(),
                title: "No float money".to_string(),
                enforces: AtLeastOne::from_vec(vec![id]).unwrap(),
                command: "cargo test".to_string(),
                proven: Proof::parse(proven).unwrap(),
                written_proof: PROOF_ON_MAIN.to_string(),
            })
            .unwrap();
        reading.locations.record(
            gate.into(),
            Location::new(
                PathBuf::from(GATE_PATH),
                BTreeMap::from([("proven".to_string(), 6)]),
            ),
        );
        WorkingTree(reading)
    }

    fn history() -> History {
        let mut on_main = KnowledgeAtRevision::default();
        let id = DecisionId::parse("D-0001").unwrap();
        on_main
            .knowledge
            .decisions
            .add(RecordedDecision {
                id: id.clone(),
                date: day("2026-12-01"),
                amended: None,
                rule: "Amounts are in cents.".to_string(),
            })
            .unwrap();
        on_main
            .knowledge
            .gates
            .add(RecordedGate {
                id: GateId::parse("no-float-money").unwrap(),
                enforces: vec![id.clone()],
                proven: Proof::parse("2026-12-20").unwrap(),
                written_proof: PROOF_ON_MAIN.to_string(),
            })
            .unwrap();
        on_main.locations.record(
            id.into(),
            Location::new(
                PathBuf::from(PATH_ON_MAIN),
                BTreeMap::from([("id".to_string(), 2)]),
            ),
        );
        History(BTreeMap::from([
            ("main".to_string(), on_main.clone()),
            ("base".to_string(), on_main),
        ]))
    }

    fn revisions(base: &str) -> Revisions {
        Revisions {
            base: Revision::parse(base).unwrap(),
            main: Revision::parse("main").unwrap(),
        }
    }

    fn naming(text: &str) -> Text {
        Text(Description::new(vec![WrittenSection::new(
            "Decisions amended",
            text,
        )]))
    }

    #[test]
    fn an_amendment_dated_and_named_is_accepted_and_listed() {
        let review = review_amendments(
            &working_tree(Some("2026-12-21")),
            &history(),
            &naming("D-0001"),
            &revisions("base"),
        )
        .unwrap();
        assert!(review.is_accepted());
        assert_eq!(review.amended, [DecisionId::parse("D-0001").unwrap()]);
    }

    #[test]
    fn each_refusal_is_reported_on_the_line_of_the_amended_key() {
        let review = review_amendments(
            &working_tree(None),
            &history(),
            &naming("None"),
            &revisions("base"),
        )
        .unwrap();
        let lines: Vec<String> = review.refused.iter().map(ToString::to_string).collect();
        assert_eq!(
            lines,
            [
                format!(
                    "{PATH}:7: D-0001 is on the main branch and its `## Decision` section differs from the one at base, so this change amends it: record the day of the amendment in an `amended` key (D-0042)"
                ),
                format!(
                    "{PATH}:7: D-0001 is on the main branch and its `## Decision` section differs from the one at base, so this change amends it, but the pull request description does not name D-0001 under `## Decisions amended` (D-0042)"
                ),
            ]
        );
    }

    #[test]
    fn a_revision_that_cannot_be_read_is_no_answer_rather_than_an_acceptance() {
        assert_eq!(
            review_amendments(
                &working_tree(None),
                &history(),
                &naming("None"),
                &revisions("gone"),
            ),
            Err(NoAnswer::Unavailable(SourceUnavailable(
                "`gone` is not a revision".to_string()
            )))
        );
    }

    #[test]
    fn a_working_tree_with_problems_gives_its_problems() {
        let mut tree = working_tree(Some("2026-12-21"));
        let problem = Finding {
            path: PathBuf::from(PATH),
            line: 1,
            message: "broken".to_string(),
        };
        tree.0.findings.push(problem.clone());
        assert_eq!(
            review_amendments(&tree, &history(), &naming("D-0001"), &revisions("base")),
            Err(NoAnswer::KnowledgeHasProblems(vec![problem]))
        );
    }

    #[test]
    fn a_gate_whose_proof_is_the_one_of_main_is_refused_on_its_proven_line() {
        let review = review_amendments(
            &working_tree_with_gate(Some("2026-12-20"), "2026-12-20"),
            &history(),
            &naming("D-0001"),
            &revisions("base"),
        )
        .unwrap();
        let lines: Vec<String> = review.refused.iter().map(ToString::to_string).collect();
        assert_eq!(
            lines,
            [format!(
                "{GATE_PATH}:6: it enforces D-0001, which this change amends, but its `proven` day and its `## Proof` section are those it had before, so its proof is the one of the main branch: inject a violation of the amended rule, watch the gate fail, and record that day in `proven` and the violation under `## Proof` (D-0005, D-0042)"
            )]
        );
    }

    #[test]
    fn a_decision_of_main_missing_at_the_head_is_refused_where_main_holds_it() {
        let mut tree = working_tree(Some("2026-12-21"));
        let mut renumbered = Reading::default();
        for scope in tree.0.knowledge.scopes() {
            renumbered.knowledge.add_scope(scope.clone()).unwrap();
        }
        for decision in tree.0.knowledge.decisions() {
            let mut decision = decision.clone();
            decision.id = DecisionId::parse("D-0099").unwrap();
            renumbered.knowledge.add_decision(decision).unwrap();
        }
        tree.0 = renumbered;
        let review =
            review_amendments(&tree, &history(), &naming("None"), &revisions("base")).unwrap();
        let lines: Vec<String> = review.refused.iter().map(ToString::to_string).collect();
        assert_eq!(
            lines,
            [format!(
                "{PATH_ON_MAIN}:2: D-0001 is on the main branch, but no decision file at the head has this id: a decision that reached the main branch is never deleted or given another id; amend it in place and keep its id, or keep its file with `status: replaced` and list D-0001 under `replaces` in the decision that takes over its subject (D-0042)"
            )]
        );
        assert!(review.amended.is_empty());
    }
}
