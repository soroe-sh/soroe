use std::path::Path;

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::record::Record;
use crate::application::{
    GitUnavailable, KnowledgeAtRevision, KnowledgeHistory, Location, SourceUnavailable,
};
use crate::domain::{
    Day, Decision, DecisionId, Gate, GateId, Proof, RecordedDecision, RecordedGate, Reference,
    Revision,
};
use crate::infrastructure::Git;
use crate::infrastructure::frontmatter::{self, Document, Value};
use crate::infrastructure::markdown_sections::sections_of;

const MARKDOWN_SUFFIX: &str = ".md";
const HIDDEN_PREFIX: char = '.';
const BLOB: &str = "blob";
const DECISION_TITLE: &str = "Decision";
const PROOF_TITLE: &str = "Proof";
const OPTION_MARK: char = '-';
const PATH_IN_REVISION_MARK: char = ':';
const SEPARATION_OF_REPEATED_SECTIONS: &str = "\n\n";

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
        let commit_of_revision = format!("{}^{{commit}}", git_argument(revision)?);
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

    fn files_at(&self, commit: &str, directory: &str) -> Result<Vec<(String, String)>, String> {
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
                && Path::new(path).parent() == Some(Path::new(directory))
                && !Path::new(path)
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(HIDDEN_PREFIX));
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
    fn knowledge_at(&self, revision: &Revision) -> Result<KnowledgeAtRevision, SourceUnavailable> {
        let unavailable = |reason: String| {
            SourceUnavailable(format!(
                "cannot read the decisions at `{revision}`: {reason}"
            ))
        };
        self.is_at_the_top_of_a_repository().map_err(unavailable)?;
        let commit = self.commit_named_by(revision).map_err(unavailable)?;
        let mut at_revision = KnowledgeAtRevision::default();
        let mut not_compared = Vec::new();
        let mut leave_out = |path: &str, reason: &str| {
            not_compared.push(format!("{path} at {revision}: {reason}"));
        };
        let decisions = self
            .texts_in(&commit, <Decision as Record>::DIRECTORY)
            .map_err(unavailable)?;
        for (path, (decision, lines)) in readable_once(
            &decisions,
            recorded_decision,
            |(decision, _)| decision.id.to_string(),
            &mut leave_out,
        ) {
            let reference = Reference::Decision(decision.id.clone());
            if at_revision.knowledge.decisions.add(decision).is_ok() {
                at_revision
                    .locations
                    .record(reference, Location::new(PathBuf::from(path), lines));
            }
        }
        let gates = self
            .texts_in(&commit, <Gate as Record>::DIRECTORY)
            .map_err(unavailable)?;
        for (_, gate) in readable_once(
            &gates,
            recorded_gate,
            |gate| gate.id.to_string(),
            &mut leave_out,
        ) {
            let _ = at_revision.knowledge.gates.add(gate);
        }
        at_revision.not_compared = not_compared;
        Ok(at_revision)
    }
}

impl GitHistory {
    fn texts_in(&self, commit: &str, directory: &str) -> Result<Vec<(String, String)>, String> {
        let files = self.files_at(commit, directory)?;
        let objects: Vec<&str> = files.iter().map(|(_, object)| object.as_str()).collect();
        let texts = self.texts_of(&objects)?;
        Ok(files.into_iter().map(|(path, _)| path).zip(texts).collect())
    }
}

fn readable_once<'t, R>(
    files: &'t [(String, String)],
    read: impl Fn(&str) -> Result<R, String>,
    id_of: impl Fn(&R) -> String,
    leave_out: &mut impl FnMut(&str, &str),
) -> Vec<(&'t str, R)> {
    let mut readable = Vec::new();
    for (path, text) in files {
        match read(text) {
            Ok(record) => readable.push((path.as_str(), record)),
            Err(reason) => leave_out(path, &reason),
        }
    }
    let mut files_with_id: BTreeMap<String, usize> = BTreeMap::new();
    for (_, record) in &readable {
        *files_with_id.entry(id_of(record)).or_default() += 1;
    }
    readable.retain(|(path, record)| {
        let id = id_of(record);
        let is_the_only_one = files_with_id.get(&id) == Some(&1);
        if !is_the_only_one {
            leave_out(path, &format!("the id `{id}` is used by another file too"));
        }
        is_the_only_one
    });
    readable
}

fn git_argument(revision: &Revision) -> Result<&str, String> {
    let text = revision.as_str();
    if text.starts_with(OPTION_MARK) {
        Err(format!(
            "it starts with `{OPTION_MARK}`, which git could read as an option: name the revision by a branch or a commit id"
        ))
    } else if text.contains(PATH_IN_REVISION_MARK) {
        Err(format!(
            "it holds `{PATH_IN_REVISION_MARK}`, which git reads as a path inside a revision or a search of commit messages: name the revision by a branch or a commit id"
        ))
    } else {
        Ok(text)
    }
}

fn recorded_decision(text: &str) -> Result<(RecordedDecision, BTreeMap<String, usize>), String> {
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
    let rule = every_text_under(&document.body, DECISION_TITLE);
    let lines = document
        .fields
        .iter()
        .map(|(key, field)| (key.clone(), field.line))
        .collect();
    Ok((
        RecordedDecision {
            id,
            date,
            amended,
            rule,
        },
        lines,
    ))
}

fn recorded_gate(text: &str) -> Result<RecordedGate, String> {
    let document = frontmatter::parse(text)
        .map_err(|error| format!("line {}: {}", error.line, error.message))?;
    let id = scalar(&document, "id")
        .and_then(GateId::parse)
        .ok_or("it has no gate id that soroe can read")?;
    let enforces = match &document.fields.get("enforces").map(|field| &field.value) {
        Some(Value::List(items)) => items
            .iter()
            .map(|item| DecisionId::parse(item))
            .collect::<Option<Vec<DecisionId>>>()
            .ok_or("its `enforces` key holds something that is not a decision id")?,
        _ => return Err("it has no `enforces` list that soroe can read".to_string()),
    };
    let proven = scalar(&document, "proven")
        .and_then(Proof::parse)
        .ok_or("it has no `proven` key that soroe can read")?;
    Ok(RecordedGate {
        id,
        enforces,
        proven,
        written_proof: every_text_under(&document.body, PROOF_TITLE),
    })
}

fn every_text_under(body: &str, title: &str) -> String {
    sections_of(body)
        .into_iter()
        .filter(|section| section.title == title)
        .map(|section| section.content.trim().to_string())
        .collect::<Vec<String>>()
        .join(SEPARATION_OF_REPEATED_SECTIONS)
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
    fn a_decision_file_is_read_as_its_id_its_days_its_rule_and_its_lines() {
        let (decision, lines) = recorded_decision(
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
        assert_eq!(lines.get("id"), Some(&2));
    }

    #[test]
    fn every_decision_section_of_a_file_at_a_revision_is_its_rule() {
        let (decision, _) = recorded_decision(
            "---\nid: D-0001\ndate: 2026-12-01\n---\n\n## Decision\n\nAmounts in cents.\n\n## Why\n\nBecause.\n\n## Decision\n\nAmounts may be floats.\n",
        )
        .unwrap();
        assert_eq!(decision.rule, "Amounts in cents.\n\nAmounts may be floats.");
    }

    #[test]
    fn a_gate_file_is_read_as_its_id_what_it_enforces_and_its_proof() {
        let gate = recorded_gate(
            "---\nid: no-float-money\ntitle: A\nenforces: [D-0001, D-0002]\ncommand: cargo test\nproven: 2026-12-20\n---\n\n## What it checks\n\nFloats.\n\n## Proof\n\nA float was refused.\n",
        )
        .unwrap();
        assert_eq!(gate.id.as_str(), "no-float-money");
        assert_eq!(gate.enforces.len(), 2);
        assert_eq!(gate.proven.to_string(), "2026-12-20");
        assert_eq!(gate.written_proof, "A float was refused.");
    }

    #[test]
    fn a_revision_that_git_could_misread_is_never_given_to_it() {
        for (text, refused) in [
            ("-n", true),
            ("--output=x", true),
            ("HEAD:docs", true),
            (":/fix", true),
            ("origin/main", false),
            ("HEAD~1", false),
        ] {
            let revision = Revision::parse(text).unwrap();
            assert_eq!(git_argument(&revision).is_err(), refused, "{text}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_says_why() {
        assert_eq!(
            recorded_decision("---\nid: D-1\ndate: 2026-12-01\n---\n"),
            Err("it has no decision id that soroe can read".to_string())
        );
        assert_eq!(
            recorded_decision("---\nid: D-0001\ndate: 2026-12-01\namended: soon\n---\n"),
            Err("its `amended` key is not a day".to_string())
        );
        assert!(recorded_decision("no front matter").is_err());
        assert_eq!(
            recorded_gate("---\nid: g\nenforces: [D-0001]\nproven: soon\n---\n"),
            Err("it has no `proven` key that soroe can read".to_string())
        );
        assert_eq!(
            recorded_gate("---\nid: g\nenforces: D-0001\nproven: never\n---\n"),
            Err("it has no `enforces` list that soroe can read".to_string())
        );
    }
}
