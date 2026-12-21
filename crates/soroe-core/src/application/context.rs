use super::check::sound_knowledge;
use super::{KnowledgeSource, NoAnswer};
use crate::domain::{Context, RepositoryPath};

pub fn contexts_of(
    source: &impl KnowledgeSource,
    paths: &[RepositoryPath],
) -> Result<Vec<Context>, NoAnswer> {
    let knowledge = sound_knowledge(source)?;
    Ok(paths
        .iter()
        .map(|path| knowledge.context_of(path))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::application::{Finding, Reading, SourceUnavailable};
    use crate::domain::{AtLeastOne, PathPattern, Scope, ScopeId};

    struct InMemory(Reading);

    impl KnowledgeSource for InMemory {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    struct Unplugged;

    impl KnowledgeSource for Unplugged {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Err(SourceUnavailable("the disk is gone".to_string()))
        }
    }

    fn reading_with_docs_scope() -> Reading {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(Scope {
                id: ScopeId::parse("docs").unwrap(),
                title: "Docs".to_string(),
                owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                    .unwrap(),
                paths: AtLeastOne::from_vec(vec![PathPattern::parse("docs/**").unwrap()]).unwrap(),
                inherits: None,
            })
            .unwrap();
        reading
    }

    fn paths(texts: &[&str]) -> Vec<RepositoryPath> {
        texts
            .iter()
            .map(|text| RepositoryPath::parse(text).unwrap())
            .collect()
    }

    #[test]
    fn answers_for_each_path_in_the_order_asked() {
        let contexts = contexts_of(
            &InMemory(reading_with_docs_scope()),
            &paths(&["src/lib.rs", "docs/README.md"]),
        )
        .unwrap();

        let answered: Vec<(&str, usize)> = contexts
            .iter()
            .map(|context| (context.path.as_str(), context.scopes.len()))
            .collect();
        assert_eq!(answered, [("src/lib.rs", 0), ("docs/README.md", 1)]);
    }

    #[test]
    fn knowledge_with_problems_gives_its_findings_instead_of_an_answer() {
        let mut reading = reading_with_docs_scope();
        let finding = Finding {
            path: PathBuf::from("docs/scopes/docs.md"),
            line: 5,
            message: "unknown key `owner`".to_string(),
        };
        reading.findings.push(finding.clone());

        assert_eq!(
            contexts_of(&InMemory(reading), &paths(&["docs/README.md"])),
            Err(NoAnswer::KnowledgeHasProblems(vec![finding]))
        );
    }

    #[test]
    fn a_source_that_cannot_be_read_is_an_error() {
        assert_eq!(
            contexts_of(&Unplugged, &paths(&["docs/README.md"])),
            Err(NoAnswer::Unavailable(SourceUnavailable(
                "the disk is gone".to_string()
            )))
        );
    }
}
