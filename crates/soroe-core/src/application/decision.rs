use super::check::sound_knowledge;
use super::{KnowledgeSource, NoAnswer};
use crate::domain::{Decision, DecisionId};

pub fn decision_of(
    source: &impl KnowledgeSource,
    id: &DecisionId,
) -> Result<Option<Decision>, NoAnswer> {
    Ok(sound_knowledge(source)?.decision(id).cloned())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::application::{Finding, Reading, SourceUnavailable};
    use crate::domain::{
        AtLeastOne, Day, DecisionText, Origin, PathPattern, Scope, ScopeId, Status,
    };

    struct InMemory(Reading);

    impl KnowledgeSource for InMemory {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
    }

    fn reading_with_one_decision() -> Reading {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(Scope {
                id: ScopeId::parse("billing").unwrap(),
                title: "Billing".to_string(),
                owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                    .unwrap(),
                paths: AtLeastOne::from_vec(vec![PathPattern::parse("billing/**").unwrap()])
                    .unwrap(),
                inherits: None,
            })
            .unwrap();
        reading
            .knowledge
            .add_decision(Decision {
                id: id("D-0001"),
                title: "Amounts in cents".to_string(),
                status: Status::Accepted,
                scope: ScopeId::parse("billing").unwrap(),
                origin: Origin::Stated,
                date: Day::parse("2026-12-21").unwrap(),
                amended: None,
                replaces: Vec::new(),
                text: DecisionText {
                    decision: "Amounts are integers.".to_string(),
                    why: "Floats round.".to_string(),
                    check: "None yet.".to_string(),
                },
            })
            .unwrap();
        reading
    }

    #[test]
    fn a_known_decision_comes_with_its_text() {
        let decision = decision_of(&InMemory(reading_with_one_decision()), &id("D-0001"))
            .unwrap()
            .unwrap();
        assert_eq!(decision.title, "Amounts in cents");
        assert_eq!(decision.text.why, "Floats round.");
    }

    #[test]
    fn an_unknown_decision_is_no_decision_rather_than_an_error() {
        assert_eq!(
            decision_of(&InMemory(reading_with_one_decision()), &id("D-0002")),
            Ok(None)
        );
    }

    #[test]
    fn knowledge_with_problems_gives_its_findings_instead_of_a_decision() {
        let mut reading = reading_with_one_decision();
        let finding = Finding {
            path: PathBuf::from("docs/decisions/notes.txt"),
            line: 1,
            message: "only Markdown knowledge files belong in this directory".to_string(),
        };
        reading.findings.push(finding.clone());
        assert_eq!(
            decision_of(&InMemory(reading), &id("D-0001")),
            Err(NoAnswer::KnowledgeHasProblems(vec![finding]))
        );
    }
}
