use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::frontmatter::{self, Document, Value};

pub const DECISIONS_DIR: &str = "docs/decisions";
pub const SCOPES_DIR: &str = "docs/scopes";
pub const GATES_DIR: &str = "docs/gates";

const DECISION_SECTIONS: [&str; 3] = ["## Decision", "## Why", "## Check"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Proposed,
    Accepted,
    Replaced,
    Rejected,
}

impl Status {
    const ALL: &str = "proposed, accepted, replaced or rejected";

    fn parse(text: &str) -> Option<Self> {
        match text {
            "proposed" => Some(Self::Proposed),
            "accepted" => Some(Self::Accepted),
            "replaced" => Some(Self::Replaced),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }

    pub fn in_force(self) -> bool {
        matches!(self, Self::Proposed | Self::Accepted)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Replaced => "replaced",
            Self::Rejected => "rejected",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Stated,
    Observed,
    Inferred,
}

impl Origin {
    const ALL: &str = "stated, observed or inferred";

    fn parse(text: &str) -> Option<Self> {
        match text {
            "stated" => Some(Self::Stated),
            "observed" => Some(Self::Observed),
            "inferred" => Some(Self::Inferred),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    Never,
    On(String),
}

impl fmt::Display for Proof {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Never => f.write_str("never"),
            Self::On(date) => f.write_str(date),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub scope: String,
    pub origin: Origin,
    pub date: String,
    pub replaces: Vec<String>,
    pub path: PathBuf,
    lines: Lines,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub id: String,
    pub title: String,
    pub owners: Vec<String>,
    pub paths: Vec<String>,
    pub inherits: Option<String>,
    pub path: PathBuf,
    lines: Lines,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    pub id: String,
    pub title: String,
    pub enforces: Vec<String>,
    pub command: String,
    pub proven: Proof,
    pub path: PathBuf,
    lines: Lines,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub path: PathBuf,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path.display(), self.line, self.message)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub decisions: Vec<Decision>,
    pub scopes: Vec<Scope>,
    pub gates: Vec<Gate>,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    pub fn decisions_without_gate(&self) -> Vec<&Decision> {
        let enforced: BTreeSet<&str> = self
            .gates
            .iter()
            .flat_map(|gate| gate.enforces.iter().map(String::as_str))
            .collect();
        self.decisions
            .iter()
            .filter(|decision| {
                decision.status.in_force() && !enforced.contains(decision.id.as_str())
            })
            .collect()
    }

    pub fn gates_never_proven(&self) -> Vec<&Gate> {
        self.gates
            .iter()
            .filter(|gate| gate.proven == Proof::Never)
            .collect()
    }
}

pub fn check(root: &Path) -> io::Result<Report> {
    let mut findings = Vec::new();
    let scopes = load(root, SCOPES_DIR, &mut findings, read_scope, slug_of)?;
    let decisions = load(
        root,
        DECISIONS_DIR,
        &mut findings,
        read_decision,
        decision_id_of,
    )?;
    let gates = load(root, GATES_DIR, &mut findings, read_gate, slug_of)?;
    check_scopes(&scopes, &mut findings);
    check_decisions(&decisions, &scopes, &mut findings);
    check_gates(&gates.items, &decisions, &mut findings);
    findings.sort();
    Ok(Report {
        decisions: decisions.items,
        scopes: scopes.items,
        gates: gates.items,
        findings,
    })
}

type Lines = BTreeMap<String, usize>;

fn line(lines: &Lines, key: &str) -> usize {
    lines.get(key).copied().unwrap_or(1)
}

fn finding(path: &Path, line: usize, message: impl Into<String>) -> Finding {
    Finding {
        path: path.to_path_buf(),
        line,
        message: message.into(),
    }
}

struct Loaded<T> {
    items: Vec<T>,
    ids_of_broken_files: BTreeSet<String>,
}

fn load<T>(
    root: &Path,
    dir: &str,
    findings: &mut Vec<Finding>,
    read: fn(&mut Reader<'_>, &str) -> Option<T>,
    id_of: fn(&str) -> Option<String>,
) -> io::Result<Loaded<T>> {
    let mut loaded = Loaded {
        items: Vec::new(),
        ids_of_broken_files: BTreeSet::new(),
    };
    let relative_dir = Path::new(dir);
    let absolute_dir = root.join(relative_dir);
    if !absolute_dir.is_dir() {
        findings.push(finding(relative_dir, 1, "this directory is missing"));
        return Ok(loaded);
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(&absolute_dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            continue;
        }
        names.push(entry.file_name());
    }
    names.sort();

    for name in names {
        let relative = relative_dir.join(&name);
        let Some(name) = name.to_str() else {
            findings.push(finding(&relative, 1, "the file name is not valid UTF-8"));
            continue;
        };
        if name == "README.md" {
            continue;
        }
        let Some(stem) = name.strip_suffix(".md") else {
            findings.push(finding(
                &relative,
                1,
                "only Markdown knowledge files belong in this directory",
            ));
            continue;
        };
        let text = match fs::read_to_string(root.join(&relative)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                findings.push(finding(&relative, 1, "the file is not valid UTF-8"));
                loaded.ids_of_broken_files.extend(id_of(stem));
                continue;
            }
            Err(error) => return Err(error),
        };
        let document = match frontmatter::parse(&text) {
            Ok(document) => document,
            Err(error) => {
                findings.push(finding(&relative, error.line, error.message));
                loaded.ids_of_broken_files.extend(id_of(stem));
                continue;
            }
        };
        let mut reader = Reader::new(&relative, &document);
        let item = read(&mut reader, stem);
        let read_without_problem = reader.finish_reading(findings);
        match item {
            Some(item) if read_without_problem => loaded.items.push(item),
            _ => loaded.ids_of_broken_files.extend(id_of(stem)),
        }
    }
    Ok(loaded)
}

struct Reader<'a> {
    path: &'a Path,
    document: &'a Document,
    seen: BTreeSet<&'static str>,
    findings: Vec<Finding>,
}

impl<'a> Reader<'a> {
    fn new(path: &'a Path, document: &'a Document) -> Self {
        Self {
            path,
            document,
            seen: BTreeSet::new(),
            findings: Vec::new(),
        }
    }

    fn report(&mut self, line: usize, message: impl Into<String>) {
        self.findings.push(finding(self.path, line, message));
    }

    fn report_at(&mut self, key: &str, message: impl Into<String>) {
        let line = self.line(key);
        self.report(line, message);
    }

    fn line(&self, key: &str) -> usize {
        self.document.fields.get(key).map_or(1, |field| field.line)
    }

    fn lines(&self) -> Lines {
        self.document
            .fields
            .iter()
            .map(|(key, field)| (key.clone(), field.line))
            .collect()
    }

    fn scalar(&mut self, key: &'static str) -> Option<String> {
        let value = self.optional_scalar(key);
        if value.is_none() && !self.document.fields.contains_key(key) {
            self.report(1, format!("the key `{key}` is missing"));
        }
        value
    }

    fn optional_scalar(&mut self, key: &'static str) -> Option<String> {
        self.seen.insert(key);
        match &self.document.fields.get(key)?.value {
            Value::Scalar(value) => Some(value.clone()),
            Value::List(_) => {
                self.report_at(key, format!("`{key}` takes one value, not a list"));
                None
            }
        }
    }

    fn list(&mut self, key: &'static str) -> Option<Vec<String>> {
        let value = self.optional_list(key);
        if value.is_none() && !self.document.fields.contains_key(key) {
            self.report(1, format!("the key `{key}` is missing"));
        }
        value
    }

    fn optional_list(&mut self, key: &'static str) -> Option<Vec<String>> {
        self.seen.insert(key);
        match &self.document.fields.get(key)?.value {
            Value::List(items) => Some(items.clone()),
            Value::Scalar(_) => {
                self.report_at(key, format!("`{key}` takes a list: write `{key}: [a, b]`"));
                None
            }
        }
    }

    fn non_empty_list(&mut self, key: &'static str) -> Option<Vec<String>> {
        let items = self.list(key)?;
        if items.is_empty() {
            self.report_at(key, format!("`{key}` needs at least one item"));
            return None;
        }
        Some(items)
    }

    fn id(&mut self, expected: &str) -> Option<String> {
        let id = self.scalar("id")?;
        if id != expected {
            self.report_at(
                "id",
                format!("the id is `{id}` but the file name says `{expected}`"),
            );
            return None;
        }
        Some(id)
    }

    fn date(&mut self, key: &'static str, text: &str) -> bool {
        let valid = is_date(text);
        if !valid {
            self.report_at(key, format!("`{text}` is not a date: write YYYY-MM-DD"));
        }
        valid
    }

    fn finish_reading(mut self, findings: &mut Vec<Finding>) -> bool {
        let unknown: Vec<(usize, String)> = self
            .document
            .fields
            .iter()
            .filter(|(key, _)| !self.seen.contains(key.as_str()))
            .map(|(key, field)| (field.line, key.clone()))
            .collect();
        for (line, key) in unknown {
            self.report(line, format!("unknown key `{key}`"));
        }
        let read_without_problem = self.findings.is_empty();
        findings.append(&mut self.findings);
        read_without_problem
    }
}

fn read_scope(reader: &mut Reader<'_>, stem: &str) -> Option<Scope> {
    if !is_slug(stem) {
        reader.report(
            1,
            "name a scope file `<id>.md`, with lowercase letters, digits and hyphens",
        );
    }
    let id = reader.id(stem);
    let title = reader.scalar("title");
    let owners = reader.non_empty_list("owners");
    let paths = reader.non_empty_list("paths");
    let inherits = reader.optional_scalar("inherits");
    Some(Scope {
        id: id?,
        title: title?,
        owners: owners?,
        paths: paths?,
        inherits,
        path: reader.path.to_path_buf(),
        lines: reader.lines(),
    })
}

fn read_decision(reader: &mut Reader<'_>, stem: &str) -> Option<Decision> {
    let expected = decision_id_of(stem);
    if expected.is_none() {
        reader.report(
            1,
            "name a decision file `D-0000-short-title.md`: `D-`, four digits, then a lowercase title",
        );
    }
    let id = match &expected {
        Some(expected) => reader.id(expected),
        None => reader.scalar("id"),
    };
    let title = reader.scalar("title");
    let status = reader.scalar("status").and_then(|text| {
        let status = Status::parse(&text);
        if status.is_none() {
            reader.report_at(
                "status",
                format!("unknown status `{text}`: use {}", Status::ALL),
            );
        }
        status
    });
    let scope = reader.scalar("scope");
    let origin = reader.scalar("origin").and_then(|text| {
        let origin = Origin::parse(&text);
        if origin.is_none() {
            reader.report_at(
                "origin",
                format!("unknown origin `{text}`: use {}", Origin::ALL),
            );
        }
        origin
    });
    let date = reader
        .scalar("date")
        .filter(|text| reader.date("date", text));
    let replaces = reader.optional_list("replaces").unwrap_or_default();
    for target in &replaces {
        if !is_decision_id(target) {
            reader.report_at(
                "replaces",
                format!("`{target}` is not a decision id: write `D-0000`"),
            );
        }
    }
    for section in DECISION_SECTIONS {
        if !reader.document.body.lines().any(|line| line == section) {
            let line = reader.document.body_line;
            reader.report(line, format!("the body has no `{section}` section"));
        }
    }
    Some(Decision {
        id: id?,
        title: title?,
        status: status?,
        scope: scope?,
        origin: origin?,
        date: date?,
        replaces,
        path: reader.path.to_path_buf(),
        lines: reader.lines(),
    })
}

fn read_gate(reader: &mut Reader<'_>, stem: &str) -> Option<Gate> {
    if !is_slug(stem) {
        reader.report(
            1,
            "name a gate file `<id>.md`, with lowercase letters, digits and hyphens",
        );
    }
    let id = reader.id(stem);
    let title = reader.scalar("title");
    let enforces = reader.non_empty_list("enforces");
    let command = reader.scalar("command");
    let proven = reader.scalar("proven").and_then(|text| {
        if text == "never" {
            Some(Proof::Never)
        } else if reader.date("proven", &text) {
            Some(Proof::On(text))
        } else {
            None
        }
    });
    Some(Gate {
        id: id?,
        title: title?,
        enforces: enforces?,
        command: command?,
        proven: proven?,
        path: reader.path.to_path_buf(),
        lines: reader.lines(),
    })
}

fn check_scopes(scopes: &Loaded<Scope>, findings: &mut Vec<Finding>) {
    let already_reported = &scopes.ids_of_broken_files;
    let scopes = &scopes.items;
    let parents: BTreeMap<&str, Option<&str>> = scopes
        .iter()
        .map(|scope| (scope.id.as_str(), scope.inherits.as_deref()))
        .collect();
    for scope in scopes {
        let Some(parent) = scope.inherits.as_deref() else {
            continue;
        };
        let at = line(&scope.lines, "inherits");
        if !parents.contains_key(parent) {
            if !already_reported.contains(parent) {
                findings.push(finding(
                    &scope.path,
                    at,
                    format!("it inherits from `{parent}`, which is not a scope"),
                ));
            }
            continue;
        }
        if inheritance_loops(parent, &parents) {
            findings.push(finding(
                &scope.path,
                at,
                "its chain of `inherits` loops back on itself",
            ));
        }
    }
}

fn inheritance_loops(first_parent: &str, parents: &BTreeMap<&str, Option<&str>>) -> bool {
    let mut ancestors_seen = BTreeSet::new();
    let mut ancestor = Some(first_parent);
    while let Some(id) = ancestor {
        if !ancestors_seen.insert(id) {
            return true;
        }
        ancestor = parents.get(id).copied().flatten();
    }
    false
}

fn check_decisions(
    decisions: &Loaded<Decision>,
    scopes: &Loaded<Scope>,
    findings: &mut Vec<Finding>,
) {
    let already_reported = &decisions.ids_of_broken_files;
    let decisions = &decisions.items;
    let scope_ids: BTreeSet<&str> = scopes
        .items
        .iter()
        .map(|scope| scope.id.as_str())
        .chain(scopes.ids_of_broken_files.iter().map(String::as_str))
        .collect();
    let mut by_id: BTreeMap<&str, &Decision> = BTreeMap::new();
    for decision in decisions {
        if let Some(first) = by_id.insert(&decision.id, decision) {
            findings.push(finding(
                &decision.path,
                line(&decision.lines, "id"),
                format!(
                    "the id `{}` is already used by {}",
                    decision.id,
                    first.path.display()
                ),
            ));
        }
    }
    let mut replaced_by_an_accepted_decision: BTreeSet<&str> = BTreeSet::new();
    for decision in decisions {
        if !scope_ids.contains(decision.scope.as_str()) {
            findings.push(finding(
                &decision.path,
                line(&decision.lines, "scope"),
                format!("`{}` is not a scope", decision.scope),
            ));
        }
        let at = line(&decision.lines, "replaces");
        for target in &decision.replaces {
            if *target == decision.id {
                findings.push(finding(
                    &decision.path,
                    at,
                    "a decision cannot replace itself",
                ));
                continue;
            }
            let Some(old) = by_id.get(target.as_str()) else {
                if !already_reported.contains(target) {
                    findings.push(finding(
                        &decision.path,
                        at,
                        format!("it replaces `{target}`, which does not exist"),
                    ));
                }
                continue;
            };
            if decision.status != Status::Accepted {
                continue;
            }
            replaced_by_an_accepted_decision.insert(target.as_str());
            if old.status != Status::Replaced {
                findings.push(finding(
                    &old.path,
                    line(&old.lines, "status"),
                    format!(
                        "{} is accepted and replaces this decision: set its status to `replaced`",
                        decision.id
                    ),
                ));
            }
        }
    }
    for decision in decisions {
        if decision.status == Status::Replaced
            && !replaced_by_an_accepted_decision.contains(decision.id.as_str())
        {
            findings.push(finding(
                &decision.path,
                line(&decision.lines, "status"),
                "the status is `replaced`, but no accepted decision replaces it",
            ));
        }
    }
}

fn check_gates(gates: &[Gate], decisions: &Loaded<Decision>, findings: &mut Vec<Finding>) {
    let by_id: BTreeMap<&str, &Decision> = decisions
        .items
        .iter()
        .map(|decision| (decision.id.as_str(), decision))
        .collect();
    for gate in gates {
        let at = line(&gate.lines, "enforces");
        for target in &gate.enforces {
            match by_id.get(target.as_str()) {
                None if decisions.ids_of_broken_files.contains(target) => {}
                None => findings.push(finding(
                    &gate.path,
                    at,
                    format!("it enforces `{target}`, which does not exist"),
                )),
                Some(decision) if !decision.status.in_force() => findings.push(finding(
                    &gate.path,
                    at,
                    format!(
                        "it enforces {target}, which is {}: an orphan gate checks a rule nobody follows",
                        decision.status
                    ),
                )),
                Some(_) => {}
            }
        }
    }
}

fn is_slug(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !text.ends_with('-')
}

fn slug_of(stem: &str) -> Option<String> {
    is_slug(stem).then(|| stem.to_string())
}

fn is_decision_id(text: &str) -> bool {
    text.strip_prefix("D-")
        .is_some_and(|digits| digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()))
}

fn decision_id_of(stem: &str) -> Option<String> {
    let (id, title) = stem.split_at_checked(6)?;
    let title = title.strip_prefix('-')?;
    (is_decision_id(id) && is_slug(title)).then(|| id.to_string())
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let number = |part: &str, len: usize| {
        (part.len() == len && part.chars().all(|c| c.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    matches!(
        (number(year, 4), number(month, 2), number(day, 2)),
        (Some(_), Some(1..=12), Some(1..=31))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_decision_file_names() {
        assert_eq!(
            decision_id_of("D-0007-one-write-path").as_deref(),
            Some("D-0007")
        );
        for stem in [
            "D-0007",
            "D-7-short",
            "d-0007-lower",
            "D-0007-Upper",
            "D-0007-",
            "notes",
        ] {
            assert_eq!(decision_id_of(stem), None, "{stem}");
        }
    }

    #[test]
    fn recognises_dates() {
        assert!(is_date("2026-12-20"));
        for text in [
            "2026-13-01",
            "2026-00-10",
            "2026-12-32",
            "26-12-20",
            "2026/12/20",
            "never",
            "",
        ] {
            assert!(!is_date(text), "{text}");
        }
    }
}
