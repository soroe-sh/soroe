use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::domain::integrity::{self, Violation};
use crate::domain::{Knowledge, Reference, SCOPES_FOLDER};

const NOT_SET_UP: &str = "no scope is written here, so this repository is not set up for soroe: run `soroe init --owner <login>`";

pub trait KnowledgeSource {
    fn read(&self) -> Result<Reading, SourceUnavailable>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceUnavailable(pub String);

impl fmt::Display for SourceUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SourceUnavailable {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    pub knowledge: Knowledge,
    pub locations: Locations,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    file: PathBuf,
    lines: BTreeMap<String, usize>,
}

impl Location {
    const FIRST_LINE: usize = 1;

    pub fn new(file: PathBuf, lines: BTreeMap<String, usize>) -> Self {
        Self { file, lines }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn line_of(&self, attribute_name: &str) -> usize {
        self.lines
            .get(attribute_name)
            .copied()
            .unwrap_or(Self::FIRST_LINE)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locations(BTreeMap<Reference, Location>);

impl Locations {
    pub fn record(&mut self, reference: Reference, location: Location) {
        self.0.insert(reference, location);
    }

    pub fn of(&self, reference: &Reference) -> Option<&Location> {
        self.0.get(reference)
    }

    fn locate(&self, violation: Violation) -> Finding {
        let Violation {
            subject,
            attribute,
            message,
        } = violation;
        match self.of(&subject) {
            Some(location) => Finding {
                path: location.file().to_path_buf(),
                line: location.line_of(attribute.name()),
                message,
            },
            None => Finding {
                path: PathBuf::from(subject.to_string()),
                line: Location::FIRST_LINE,
                message,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub path: PathBuf,
    pub line: usize,
    pub message: String,
}

impl Finding {
    pub fn not_set_up() -> Self {
        Self {
            path: PathBuf::from(SCOPES_FOLDER),
            line: Location::FIRST_LINE,
            message: NOT_SET_UP.to_string(),
        }
    }

    pub fn is_not_set_up(&self) -> bool {
        *self == Self::not_set_up()
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path.display(), self.line, self.message)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub knowledge: Knowledge,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoAnswer {
    KnowledgeHasProblems(Vec<Finding>),
    Unavailable(SourceUnavailable),
}

impl From<SourceUnavailable> for NoAnswer {
    fn from(error: SourceUnavailable) -> Self {
        Self::Unavailable(error)
    }
}

pub(super) fn sound_knowledge(source: &impl KnowledgeSource) -> Result<Knowledge, NoAnswer> {
    Ok(sound_knowledge_and_locations(source)?.0)
}

pub(super) fn sound_knowledge_and_locations(
    source: &impl KnowledgeSource,
) -> Result<(Knowledge, Locations), NoAnswer> {
    let (report, locations) = checked(source)?;
    if !report.is_clean() {
        return Err(NoAnswer::KnowledgeHasProblems(report.findings));
    }
    Ok((report.knowledge, locations))
}

pub fn check(source: &impl KnowledgeSource) -> Result<Report, SourceUnavailable> {
    Ok(checked(source)?.0)
}

fn checked(source: &impl KnowledgeSource) -> Result<(Report, Locations), SourceUnavailable> {
    let Reading {
        knowledge,
        locations,
        mut findings,
    } = source.read()?;
    findings.extend(
        integrity::violations(&knowledge)
            .into_iter()
            .map(|violation| locations.locate(violation)),
    );
    findings.sort();
    let report = Report {
        knowledge,
        findings,
    };
    Ok((report, locations))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Day, Decision, DecisionId, DecisionText, Origin, ScopeId, Status};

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

    fn a_decision_in_an_unknown_scope() -> Decision {
        Decision {
            id: DecisionId::parse("D-0001").unwrap(),
            title: "Amounts in cents".to_string(),
            status: Status::Accepted,
            scope: ScopeId::parse("billing").unwrap(),
            origin: Origin::Stated,
            date: Day::parse("2026-12-20").unwrap(),
            amended: None,
            replaces: Vec::new(),
            text: DecisionText::default(),
        }
    }

    #[test]
    fn a_violation_is_reported_where_the_source_says_it_is_written() {
        let decision = a_decision_in_an_unknown_scope();
        let mut reading = Reading::default();
        reading.locations.record(
            decision.id.clone().into(),
            Location::new(
                PathBuf::from("decisions/D-0001-amounts-in-cents.md"),
                BTreeMap::from([("scope".to_string(), 5)]),
            ),
        );
        reading.knowledge.add_decision(decision).unwrap();

        let report = check(&InMemory(reading)).unwrap();

        let findings: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
        assert_eq!(
            findings,
            ["decisions/D-0001-amounts-in-cents.md:5: `billing` is not a scope"]
        );
    }

    #[test]
    fn what_the_source_found_while_reading_is_reported_too() {
        let reading = Reading {
            findings: vec![Finding {
                path: PathBuf::from("decisions/notes.txt"),
                line: 1,
                message: "only Markdown knowledge files belong in this directory".to_string(),
            }],
            ..Reading::default()
        };

        let report = check(&InMemory(reading.clone())).unwrap();

        assert_eq!(report.findings, reading.findings);
        assert!(!report.is_clean());
    }

    #[test]
    fn a_source_that_cannot_be_read_is_an_error_not_a_finding() {
        assert_eq!(
            check(&Unplugged),
            Err(SourceUnavailable("the disk is gone".to_string()))
        );
    }
}
