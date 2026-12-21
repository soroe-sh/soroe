#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use soroe_core::application::{self, Report};
use soroe_core::infrastructure::KnowledgeFiles;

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
