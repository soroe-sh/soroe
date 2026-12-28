use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{FIRST_LINE, finding};
use crate::application::{Finding, Location};
use crate::domain::{AtLeastOne, Day, DecisionId, Owner, PathPattern, ScopeId, TicketId};
use crate::infrastructure::frontmatter::{Document, Value};
use crate::infrastructure::markdown_sections::{headings_of, sections_of};

const LEVEL_TWO_HEADING_PREFIX: &str = "## ";

pub(super) struct Fields<'a> {
    path: &'a Path,
    document: &'a Document,
    seen: BTreeSet<&'static str>,
    findings: Vec<Finding>,
}

impl<'a> Fields<'a> {
    pub(super) fn new(path: &'a Path, document: &'a Document) -> Self {
        Self {
            path,
            document,
            seen: BTreeSet::new(),
            findings: Vec::new(),
        }
    }

    pub(super) fn location(&self) -> Location {
        let lines = self
            .document
            .fields
            .iter()
            .map(|(key, field)| (key.clone(), field.line))
            .collect();
        Location::new(self.path.to_path_buf(), lines)
    }

    pub(super) fn report(&mut self, line: usize, message: impl Into<String>) {
        self.findings.push(finding(self.path, line, message));
    }

    fn report_at(&mut self, key: &str, message: impl Into<String>) {
        let line = self
            .document
            .fields
            .get(key)
            .map_or(FIRST_LINE, |field| field.line);
        self.report(line, message);
    }

    pub(super) fn report_not_a_day(&mut self, key: &str, text: &str) {
        self.report_at(
            key,
            format!("`{text}` is not a date: write YYYY-MM-DD, a day that exists in the calendar"),
        );
    }

    fn report_if_missing(&mut self, key: &str) {
        if !self.document.fields.contains_key(key) {
            self.report(FIRST_LINE, format!("the key `{key}` is missing"));
        }
    }

    pub(super) fn scalar(&mut self, key: &'static str) -> Option<String> {
        self.report_if_missing(key);
        self.optional_scalar(key)
    }

    pub(super) fn optional_scalar(&mut self, key: &'static str) -> Option<String> {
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
        self.report_if_missing(key);
        self.optional_list(key)
    }

    pub(super) fn optional_list(&mut self, key: &'static str) -> Option<Vec<String>> {
        self.seen.insert(key);
        match &self.document.fields.get(key)?.value {
            Value::List(items) => Some(items.clone()),
            Value::Scalar(_) => {
                self.report_at(key, format!("`{key}` takes a list: write `{key}: [a, b]`"));
                None
            }
        }
    }

    pub(super) fn at_least_one(&mut self, key: &'static str) -> Option<AtLeastOne<String>> {
        let items = AtLeastOne::from_vec(self.list(key)?);
        if items.is_none() {
            self.report_at(key, format!("`{key}` needs at least one item"));
        }
        items
    }

    pub(super) fn id_matching(&mut self, announced: &str) -> Option<String> {
        let id = self.scalar("id")?;
        if id != announced {
            self.report_at(
                "id",
                format!("the id is `{id}` but the file name says `{announced}`"),
            );
            return None;
        }
        Some(id)
    }

    pub(super) fn one_of<T>(
        &mut self,
        key: &'static str,
        parse: fn(&str) -> Option<T>,
        choices: &str,
    ) -> Option<T> {
        let text = self.scalar(key)?;
        let choice = parse(&text);
        if choice.is_none() {
            self.report_at(key, format!("unknown {key} `{text}`: use {choices}"));
        }
        choice
    }

    pub(super) fn day(&mut self, key: &'static str, text: &str) -> Option<Day> {
        let day = Day::parse(text);
        if day.is_none() {
            self.report_not_a_day(key, text);
        }
        day
    }

    pub(super) fn scope_id(
        &mut self,
        key: &'static str,
        text: &str,
        refusal: fn(&str) -> String,
    ) -> Option<ScopeId> {
        let id = ScopeId::parse(text);
        if id.is_none() {
            self.report_at(key, refusal(text));
        }
        id
    }

    pub(super) fn decision_id(&mut self, key: &'static str, text: &str) -> Option<DecisionId> {
        let id = DecisionId::parse(text);
        if id.is_none() {
            self.report_at(
                key,
                format!("`{text}` is not a decision id: write `D-0000`"),
            );
        }
        id
    }

    pub(super) fn path_pattern(&mut self, key: &'static str, text: &str) -> Option<PathPattern> {
        match PathPattern::parse(text) {
            Ok(pattern) => Some(pattern),
            Err(refusal) => {
                self.report_at(key, format!("`{text}` is not a path pattern: {refusal}"));
                None
            }
        }
    }

    pub(super) fn owner(&mut self, key: &'static str, text: &str) -> Option<Owner> {
        match Owner::parse(text) {
            Ok(owner) => Some(owner),
            Err(refusal) => {
                self.report_at(key, refusal.to_string());
                None
            }
        }
    }

    pub(super) fn ticket_id(&mut self, key: &'static str, text: &str) -> Option<TicketId> {
        let id = TicketId::parse(text);
        if id.is_none() {
            self.report_at(key, format!("`{text}` is not a ticket id: write `T-0000`"));
        }
        id
    }

    pub(super) fn require_sections(&mut self, sections: &[&str]) {
        for section in sections {
            if !self.document.body.lines().any(|line| line == *section) {
                let line = self.document.body_line;
                self.report(line, format!("the body has no `{section}` section"));
            }
        }
    }

    pub(super) fn require_written_sections(&mut self, sections: &[&str]) {
        for section in sections {
            match self.section(section) {
                None => {
                    let line = self.document.body_line;
                    self.report(line, format!("the body has no `{section}` section"));
                }
                Some((line, written)) if written.is_empty() => {
                    self.report(line, format!("the `{section}` section is empty"));
                }
                Some(_) => {}
            }
        }
    }

    pub(super) fn refuse_repeated_headings(&mut self) {
        let mut first_lines: BTreeMap<String, usize> = BTreeMap::new();
        for heading in headings_of(&self.document.body) {
            let line = self.document.body_line + heading.line_index;
            match first_lines.get(&heading.title) {
                Some(first) => {
                    let first = *first;
                    self.report(
                        line,
                        format!(
                            "the heading `## {}` is already on line {first}: soroe reads one section of each title and a reader cannot tell which, so keep one and merge the other into it",
                            heading.title
                        ),
                    );
                }
                None => {
                    first_lines.insert(heading.title, line);
                }
            }
        }
    }

    pub(super) fn text_under(&self, heading: &str) -> String {
        let title = heading.trim_start_matches(LEVEL_TWO_HEADING_PREFIX);
        sections_of(&self.document.body)
            .into_iter()
            .find(|section| section.title == title)
            .map(|section| section.content.trim().to_string())
            .unwrap_or_default()
    }

    pub(super) fn lines_under(&self, heading: &str) -> Vec<&'a str> {
        self.section(heading)
            .map(|(_, written)| written)
            .unwrap_or_default()
    }

    fn section(&self, heading: &str) -> Option<(usize, Vec<&'a str>)> {
        let document: &'a Document = self.document;
        let mut lines = document.body.lines().enumerate();
        let (index, _) = lines.find(|(_, line)| *line == heading)?;
        let written = lines
            .map(|(_, line)| line)
            .take_while(|line| !line.starts_with(LEVEL_TWO_HEADING_PREFIX))
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        Some((document.body_line + index, written))
    }

    pub(super) fn finish_reading(mut self, findings: &mut Vec<Finding>) -> bool {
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
