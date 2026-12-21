use std::path::Path;

use super::fields::Fields;
use super::record::{DECISION, Record};
use crate::application::{GitUnavailable, KnowledgeHistory, SourceUnavailable};
use crate::domain::{Day, Decision, DecisionId, RecordedDecision, RecordedDecisions, Revision};
use crate::infrastructure::Git;
use crate::infrastructure::frontmatter::{self, Document, Value};

const MARKDOWN_SUFFIX: &str = ".md";
const BLOB: &str = "blob";

pub struct GitHistory {
    git: Git,
}

impl GitHistory {
    pub fn at(root: &Path) -> Self {
        Self {
            git: Git::in_directory(root),
        }
    }

    fn is_at_the_top_of_a_repository(&self) -> Result<(), String> {
        let prefix = self.git.run(&["rev-parse", "--show-prefix"], "").map_err(
            |GitUnavailable(reason)| {
                format!("the root is not in a git repository that soroe can read ({reason})")
            },
        )?;
        if prefix.trim().is_empty() {
            Ok(())
        } else {
            Err(format!(
                "the root is the directory `{}` inside a git repository, not its top, so the history git keeps is not the history of its decisions",
                prefix.trim().trim_end_matches('/')
            ))
        }
    }

    fn commit_named_by(&self, revision: &Revision) -> Result<String, String> {
        let commit_of_revision = format!("{revision}^{{commit}}");
        self.git
            .run(
                &[
                    "rev-parse",
                    "--verify",
                    "--end-of-options",
                    &commit_of_revision,
                ],
                "",
            )
            .map(|answer| answer.trim().to_string())
            .map_err(|GitUnavailable(reason)| {
                format!("it names no commit that git can read here, so soroe cannot tell what changed ({reason})")
            })
    }

    fn decision_files_at(&self, commit: &str) -> Result<Vec<(String, String)>, String> {
        let directory = <Decision as Record>::DIRECTORY;
        let listing = self
            .git
            .run(
                &[
                    "ls-tree",
                    "-r",
                    "-z",
                    "--full-tree",
                    commit,
                    "--",
                    directory,
                ],
                "",
            )
            .map_err(|GitUnavailable(reason)| reason)?;
        let mut files = Vec::new();
        for entry in listing.split('\0').filter(|entry| !entry.is_empty()) {
            let (description, path) = entry
                .split_once('\t')
                .ok_or_else(|| format!("git listed `{entry}`, which soroe cannot read"))?;
            let mut words = description.split(' ');
            let (_mode, kind, object) = (words.next(), words.next(), words.next());
            let is_a_decision_file = kind == Some(BLOB)
                && path.ends_with(MARKDOWN_SUFFIX)
                && Path::new(path).parent() == Some(Path::new(directory));
            if let (true, Some(object)) = (is_a_decision_file, object) {
                files.push((path.to_string(), object.to_string()));
            }
        }
        Ok(files)
    }

    fn texts_of(&self, objects: &[&str]) -> Result<Vec<String>, String> {
        if objects.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = objects.join("\n");
        input.push('\n');
        let answer = self
            .git
            .run(&["cat-file", "--batch"], &input)
            .map_err(|GitUnavailable(reason)| reason)?;
        let mut rest = answer.as_str();
        let mut texts = Vec::new();
        for object in objects {
            let (header, after) = rest
                .split_once('\n')
                .ok_or_else(|| format!("git gave no content for the object {object}"))?;
            let size = header
                .strip_prefix(*object)
                .and_then(|kind_and_size| kind_and_size.strip_prefix(" blob "))
                .and_then(|size| size.parse::<usize>().ok())
                .ok_or_else(|| format!("git answered `{header}` for the object {object}"))?;
            let text = after
                .get(..size)
                .ok_or_else(|| format!("git cut the content of the object {object} short"))?;
            texts.push(text.to_string());
            rest = after
                .get(size..)
                .and_then(|after_text| after_text.strip_prefix('\n'))
                .ok_or_else(|| format!("git cut the content of the object {object} short"))?;
        }
        Ok(texts)
    }
}

impl KnowledgeHistory for GitHistory {
    fn decisions_at(&self, revision: &Revision) -> Result<RecordedDecisions, SourceUnavailable> {
        let unavailable = |reason: String| {
            SourceUnavailable(format!(
                "cannot read the decisions at `{revision}`: {reason}"
            ))
        };
        self.is_at_the_top_of_a_repository().map_err(unavailable)?;
        let commit = self.commit_named_by(revision).map_err(unavailable)?;
        let files = self.decision_files_at(&commit).map_err(unavailable)?;
        let objects: Vec<&str> = files.iter().map(|(_, object)| object.as_str()).collect();
        let texts = self.texts_of(&objects).map_err(unavailable)?;
        let mut decisions = RecordedDecisions::default();
        for ((path, _), text) in files.iter().zip(texts) {
            let decision = recorded_decision(Path::new(path), &text)
                .map_err(|reason| unavailable(format!("{path}: {reason}")))?;
            decisions.add(decision).map_err(|id| {
                unavailable(format!("{path}: the id `{id}` is used by another file too"))
            })?;
        }
        Ok(decisions)
    }
}

fn recorded_decision(path: &Path, text: &str) -> Result<RecordedDecision, String> {
    let document = frontmatter::parse(text)
        .map_err(|error| format!("line {}: {}", error.line, error.message))?;
    let id = scalar(&document, "id")
        .and_then(DecisionId::parse)
        .ok_or("it has no decision id that soroe can read")?;
    let date = scalar(&document, "date")
        .and_then(Day::parse)
        .ok_or("it has no `date` that soroe can read")?;
    let amended = match document.fields.get("amended") {
        None => None,
        Some(_) => Some(
            scalar(&document, "amended")
                .and_then(Day::parse)
                .ok_or("its `amended` key is not a day")?,
        ),
    };
    let rule = Fields::new(path, &document).text_under(DECISION);
    Ok(RecordedDecision {
        id,
        date,
        amended,
        rule,
    })
}

fn scalar<'a>(document: &'a Document, key: &str) -> Option<&'a str> {
    match &document.fields.get(key)?.value {
        Value::Scalar(value) => Some(value),
        Value::List(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_file_is_read_as_its_id_its_days_and_its_rule() {
        let decision = recorded_decision(
            Path::new("docs/decisions/D-0001-a.md"),
            "---\nid: D-0001\ntitle: A\ndate: 2026-12-01\namended: 2026-12-21\nfuture-key: kept\n---\n\n## Decision\n\nAmounts in mills.\n\n## Why\n\nBecause.\n",
        )
        .unwrap();
        assert_eq!(decision.id.as_str(), "D-0001");
        assert_eq!(decision.date.to_string(), "2026-12-01");
        assert_eq!(
            decision.amended.map(|day| day.to_string()),
            Some("2026-12-21".to_string())
        );
        assert_eq!(decision.rule, "Amounts in mills.");
    }

    #[test]
    fn a_decision_file_that_cannot_be_read_says_why() {
        let path = Path::new("docs/decisions/D-0001-a.md");
        assert_eq!(
            recorded_decision(path, "---\nid: D-1\ndate: 2026-12-01\n---\n"),
            Err("it has no decision id that soroe can read".to_string())
        );
        assert_eq!(
            recorded_decision(
                path,
                "---\nid: D-0001\ndate: 2026-12-01\namended: soon\n---\n"
            ),
            Err("its `amended` key is not a day".to_string())
        );
        assert!(recorded_decision(path, "no front matter").is_err());
    }
}
