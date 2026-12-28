#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const STATUSES_IN_FORCE: [&str; 2] = ["status: accepted", "status: proposed"];

struct LockedPackage {
    name: String,
    comes_from_outside: bool,
    dependencies: Vec<String>,
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

fn quoted(line: &str) -> Option<&str> {
    let start = line.find('"')? + 1;
    let end = start + line[start..].find('"')?;
    Some(&line[start..end])
}

fn locked_packages(lock: &str) -> Vec<LockedPackage> {
    lock.split("[[package]]")
        .skip(1)
        .map(|block| {
            let mut name = String::new();
            let mut comes_from_outside = false;
            let mut dependencies = Vec::new();
            let mut inside_dependencies = false;
            for line in block.lines() {
                if inside_dependencies {
                    match quoted(line) {
                        Some(entry) => {
                            let crate_name = entry.split(' ').next().unwrap();
                            dependencies.push(crate_name.to_owned());
                        }
                        None => inside_dependencies = false,
                    }
                } else if line.starts_with("name = ") {
                    name = quoted(line).unwrap().to_owned();
                } else if line.starts_with("source = ") {
                    comes_from_outside = true;
                } else if line.starts_with("dependencies = [") {
                    inside_dependencies = true;
                }
            }
            LockedPackage {
                name,
                comes_from_outside,
                dependencies,
            }
        })
        .collect()
}

fn crates_chosen_by_the_workspace(lock: &str) -> BTreeMap<String, BTreeSet<String>> {
    let packages = locked_packages(lock);
    let outside: BTreeSet<&str> = packages
        .iter()
        .filter(|package| package.comes_from_outside)
        .map(|package| package.name.as_str())
        .collect();
    let mut chosen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for member in packages
        .iter()
        .filter(|package| !package.comes_from_outside)
    {
        for dependency in &member.dependencies {
            if outside.contains(dependency.as_str()) {
                chosen
                    .entry(dependency.clone())
                    .or_default()
                    .insert(member.name.clone());
            }
        }
    }
    chosen
}

fn decisions_in_force(root: &Path) -> Vec<String> {
    let mut decisions = Vec::new();
    for entry in fs::read_dir(root.join("docs/decisions")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        if STATUSES_IN_FORCE
            .iter()
            .any(|status| text.lines().any(|line| line == *status))
        {
            decisions.push(text);
        }
    }
    decisions
}

fn crates_no_decision_names(lock: &str, decisions: &[String]) -> Vec<String> {
    crates_chosen_by_the_workspace(lock)
        .into_iter()
        .filter(|(name, _)| {
            let named = format!("`{name}`");
            !decisions.iter().any(|decision| decision.contains(&named))
        })
        .map(|(name, members)| {
            let members: Vec<String> = members.into_iter().collect();
            format!(
                "no decision in force names the crate `{name}`, which {} depends on",
                members.join(" and ")
            )
        })
        .collect()
}

#[test]
fn every_crate_the_workspace_depends_on_is_named_in_a_decision() {
    let root = workspace_root();
    let lock = fs::read_to_string(root.join("Cargo.lock")).unwrap();
    let problems = crates_no_decision_names(&lock, &decisions_in_force(&root));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

const LOCK_WITH_ONE_OUTSIDE_CRATE: &str = "\
version = 4

[[package]]
name = \"itoa\"
version = \"1.0.0\"
source = \"registry+https://github.com/rust-lang/crates.io-index\"

[[package]]
name = \"parser\"
version = \"2.0.0\"
source = \"registry+https://github.com/rust-lang/crates.io-index\"
dependencies = [
 \"itoa\",
]

[[package]]
name = \"tool-cli\"
version = \"0.0.0\"
dependencies = [
 \"parser 2.0.0 (registry+https://github.com/rust-lang/crates.io-index)\",
 \"tool-core\",
]

[[package]]
name = \"tool-core\"
version = \"0.0.0\"
";

#[test]
fn a_crate_that_a_member_depends_on_needs_a_decision_and_what_it_brings_does_not() {
    let problems = crates_no_decision_names(LOCK_WITH_ONE_OUTSIDE_CRATE, &[]);
    assert_eq!(
        problems,
        ["no decision in force names the crate `parser`, which tool-cli depends on"]
    );
}

#[test]
fn a_decision_names_a_crate_between_backticks() {
    let naming = [String::from(
        "status: proposed\nJSON is read with `parser`.",
    )];
    assert!(crates_no_decision_names(LOCK_WITH_ONE_OUTSIDE_CRATE, &naming).is_empty());
    let in_passing = [String::from("status: proposed\nA parser is needed.")];
    assert_eq!(
        crates_no_decision_names(LOCK_WITH_ONE_OUTSIDE_CRATE, &in_passing).len(),
        1
    );
}

#[test]
fn a_workspace_with_no_outside_crate_has_nothing_to_name() {
    let lock = "version = 4\n\n[[package]]\nname = \"tool-core\"\nversion = \"0.0.0\"\n";
    assert!(crates_no_decision_names(lock, &[]).is_empty());
}
