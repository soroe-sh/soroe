#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use soroe_core::application::{self, Report, check_intent_record};
use soroe_core::domain::{IntentSection, Shortfall};
use soroe_core::infrastructure::{KnowledgeFiles, TextDescription};

const WORKFLOW: &str = ".github/workflows/gates.yml";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn report_on_this_repository() -> Report {
    application::check(&KnowledgeFiles::at(repository())).unwrap()
}

#[test]
fn the_repository_knowledge_is_clean() {
    let report = report_on_this_repository();
    let findings: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
    assert!(report.is_clean(), "\n{}", findings.join("\n"));
    assert!(
        report.knowledge.decisions().next().is_some(),
        "no decision was read"
    );
    assert!(
        report.knowledge.gates().next().is_some(),
        "no gate was read"
    );
}

#[test]
fn every_gate_is_a_ci_step_with_the_same_command() {
    let workflow = fs::read_to_string(repository().join(WORKFLOW)).unwrap();
    let lines: Vec<&str> = workflow.lines().map(str::trim).collect();
    for gate in report_on_this_repository().knowledge.gates() {
        let name = format!("- name: {}", gate.id);
        let run = format!("run: {}", gate.command);
        let step = lines.iter().position(|line| *line == name);
        let Some(step) = step else {
            panic!("{WORKFLOW} has no step named `{}`", gate.id);
        };
        assert_eq!(
            lines.get(step + 1).copied(),
            Some(run.as_str()),
            "the step `{}` of {WORKFLOW} does not run the command registered for that gate",
            gate.id
        );
    }
}

const PULL_REQUEST_TEMPLATE: &str = ".github/pull_request_template.md";

fn template() -> String {
    fs::read_to_string(repository().join(PULL_REQUEST_TEMPLATE)).unwrap()
}

#[test]
fn the_pull_request_template_has_the_five_sections_of_the_intent_record_in_order() {
    let headings: Vec<String> = template()
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .map(str::to_string)
        .collect();
    let titles: Vec<&str> = IntentSection::IN_ORDER.map(IntentSection::title).to_vec();
    assert_eq!(headings, titles);
}

#[test]
fn the_untouched_pull_request_template_is_refused_because_every_section_is_empty() {
    let shortfalls = check_intent_record(&TextDescription::new(template())).unwrap();
    assert_eq!(shortfalls, IntentSection::IN_ORDER.map(Shortfall::Empty));
}
