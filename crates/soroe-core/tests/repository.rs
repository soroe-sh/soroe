//! soroe is its own first client: this repository's knowledge files must pass
//! the check they define, and its gates must be the ones CI runs.

// A test helper that cannot set up its fixture has nothing better to do than panic.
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

/// A gate file and the CI workflow are two descriptions of the same check.
/// Each gate must be a workflow step with the same name and the same command,
/// so that the registry cannot drift from what actually runs.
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
