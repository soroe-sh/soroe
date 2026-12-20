#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use soroe_core::knowledge;

const WORKFLOW: &str = ".github/workflows/gates.yml";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_repository_knowledge_is_clean() {
    let report = knowledge::check(&repository()).unwrap();
    let findings: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
    assert!(report.is_clean(), "\n{}", findings.join("\n"));
    assert!(!report.decisions.is_empty(), "no decision was read");
    assert!(!report.gates.is_empty(), "no gate was read");
}

#[test]
fn every_gate_is_a_ci_step_with_the_same_command() {
    let root = repository();
    let workflow = fs::read_to_string(root.join(WORKFLOW)).unwrap();
    let lines: Vec<&str> = workflow.lines().map(str::trim).collect();
    let report = knowledge::check(&root).unwrap();
    for gate in &report.gates {
        let name = format!("- name: {}", gate.id);
        let run = format!("run: {}", gate.command);
        let step = lines.iter().position(|line| *line == name);
        let Some(step) = step else {
            panic!("{WORKFLOW} has no step named `{}`", gate.id);
        };
        assert_eq!(
            lines.get(step + 1).copied(),
            Some(run.as_str()),
            "the step `{}` of {WORKFLOW} does not run the command of {}",
            gate.id,
            gate.path.display()
        );
    }
}
