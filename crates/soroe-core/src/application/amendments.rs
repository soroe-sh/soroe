use std::path::PathBuf;

use super::check::sound_knowledge_and_locations;
use super::{DescriptionSource, Finding, KnowledgeSource, Locations, NoAnswer, SourceUnavailable};
use crate::domain::{Change, DecisionId, RecordedDecisions, Reference, Revision};

const LINE_OF_THE_AMENDMENT: &str = "amended";

pub trait KnowledgeHistory {
    fn decisions_at(&self, revision: &Revision) -> Result<RecordedDecisions, SourceUnavailable>;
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
    let main = history.decisions_at(&revisions.main)?;
    let base = history.decisions_at(&revisions.base)?;
    let description = description.read()?;
    let head = RecordedDecisions::from(&knowledge);
    let change = Change {
        main: &main,
        base: &base,
        head: &head,
    };
    let mut review = AmendmentReview::default();
    for amendment in change.amendments() {
        let id = amendment.id();
        review.amended.push(id.clone());
        for refusal in amendment.refusals(&description) {
            review.refused.push(finding_on(
                &locations,
                id,
                refusal.message(id, &revisions.base),
            ));
        }
    }
    Ok(review)
}

fn finding_on(locations: &Locations, id: &DecisionId, message: String) -> Finding {
    match locations.of(&Reference::Decision(id.clone())) {
        Some(location) => Finding {
            path: location.file().to_path_buf(),
            line: location.line_of(LINE_OF_THE_AMENDMENT),
            message,
        },
        None => Finding {
            path: PathBuf::from(id.to_string()),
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
        AtLeastOne, Day, Decision, DecisionText, Description, Origin, PathPattern,
        RecordedDecision, Scope, ScopeId, Status, WrittenSection,
    };

    struct WorkingTree(Reading);

    impl KnowledgeSource for WorkingTree {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    struct History(BTreeMap<String, RecordedDecisions>);

    impl KnowledgeHistory for History {
        fn decisions_at(
            &self,
            revision: &Revision,
        ) -> Result<RecordedDecisions, SourceUnavailable> {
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

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn working_tree(amended: Option<&str>) -> WorkingTree {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(Scope {
                id: ScopeId::parse("billing").unwrap(),
                title: "Billing".to_string(),
                owners: AtLeastOne::from_vec(vec!["ana".to_string()]).unwrap(),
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
            id.into(),
            Location::new(
                PathBuf::from(PATH),
                BTreeMap::from([("amended".to_string(), 7)]),
            ),
        );
        WorkingTree(reading)
    }

    fn history() -> History {
        let mut on_main = RecordedDecisions::default();
        on_main
            .add(RecordedDecision {
                id: DecisionId::parse("D-0001").unwrap(),
                date: day("2026-12-01"),
                amended: None,
                rule: "Amounts are in cents.".to_string(),
            })
            .unwrap();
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
}
