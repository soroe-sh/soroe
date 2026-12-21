#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const CENTS: &str = "docs/decisions/D-0001-amounts-in-cents.md";
const MILLS: &str = "docs/decisions/D-0001-amounts-in-mills.md";
const GATE: &str = "docs/gates/no-float-money.md";
const FRESH: &str = "docs/decisions/D-0002-refunds-in-full.md";
const NAMING_NONE: &str = "## Decisions amended\n\nNone.\n";
const NAMING_D_0001: &str = "## Decisions amended\n\nD-0001, amounts move to mills.\n";

struct Repository {
    root: PathBuf,
}

impl Repository {
    fn new(name: &str, object_format: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("soroe-amendments-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repository = Self { root };
        repository.git(&[
            "init",
            "-q",
            "-b",
            "main",
            &format!("--object-format={object_format}"),
        ]);
        repository.write(
            "docs/scopes/billing.md",
            "---\nid: billing\ntitle: Billing\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        repository.write(CENTS, &decision("D-0001", "", "Amounts are in cents."));
        repository.write(GATE, &gate("2026-12-01"));
        repository.commit("Decide on cents");
        repository
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, arguments: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args([
                "-c",
                "user.name=soroe test",
                "-c",
                "user.email=test@soroe.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(arguments)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn amendments(&self, base: &str, description: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(["amendments", "--base", base, "--main", "main", "--root"])
            .arg(&self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(description.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn decision(id: &str, amended: &str, rule: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: Amounts\nstatus: accepted\nscope: billing\norigin: stated\ndate: 2026-12-01\n{amended}---\n\n## Decision\n\n{rule}\n\n## Why\n\nFloats round.\n\n## Check\n\nThe gate no-float-money.\n"
    )
}

fn gate(proven: &str) -> String {
    format!(
        "---\nid: no-float-money\ntitle: No float money\nenforces: [D-0001]\ncommand: cargo test\nproven: {proven}\n---\n\n## What it checks\n\nText.\n\n## Proof\n\nText.\n"
    )
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn on_a_branch(repository: &Repository) -> String {
    repository.git(&["switch", "-q", "-c", "change"]);
    repository.git(&["rev-parse", "HEAD"])
}

#[test]
fn a_change_that_leaves_the_rules_alone_amends_nothing() {
    let repository = Repository::new("untouched", "sha256");
    let base = on_a_branch(&repository);
    let output = repository.amendments(&base, "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        stdout(&output),
        "soroe amendments: this change amends no decision of the main branch\n"
    );
}

#[test]
fn an_amendment_is_refused_until_it_is_dated_and_named() {
    let repository = Repository::new("amended", "sha256");
    let base = on_a_branch(&repository);
    repository.write(CENTS, &decision("D-0001", "", "Amounts are in mills."));
    let output = repository.amendments(&base, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        stdout(&output),
        format!(
            "{CENTS}:1: D-0001 is on the main branch and its `## Decision` section differs from the one at {base}, so this change amends it: record the day of the amendment in an `amended` key (D-0042)\n\nsoroe: 1 problem in 1 file\n"
        )
    );

    repository.write(
        CENTS,
        &decision("D-0001", "amended: 2026-12-21\n", "Amounts are in mills."),
    );
    repository.write(GATE, &gate("2026-12-21"));
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout(&output).starts_with(&format!(
            "{CENTS}:8: D-0001 is on the main branch and its `## Decision` section differs from the one at {base}, so this change amends it, but the pull request description does not name D-0001 under `## Decisions amended` (D-0042)\n"
        )),
        "{}",
        stdout(&output)
    );

    let output = repository.amendments(&base, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        stdout(&output),
        "soroe amendments: D-0001 is amended, dated and named\n"
    );
}

#[test]
fn a_decision_that_is_not_on_main_is_edited_freely() {
    let repository = Repository::new("fresh", "sha1");
    on_a_branch(&repository);
    repository.write(FRESH, &decision("D-0002", "", "Refunds are whole."));
    let base = repository.commit("Propose refunds in full");
    repository.write(FRESH, &decision("D-0002", "", "Refunds are partial."));
    let output = repository.amendments(&base, "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn a_renamed_decision_is_followed_by_its_id() {
    let repository = Repository::new("renamed", "sha256");
    let base = on_a_branch(&repository);
    repository.git(&["mv", CENTS, MILLS]);
    repository.write(MILLS, &decision("D-0001", "", "Amounts are in mills."));
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(stdout(&output).starts_with(MILLS), "{}", stdout(&output));
    assert!(
        stdout(&output).contains("soroe: 2 problems in 1 file"),
        "{}",
        stdout(&output)
    );

    repository.write(
        MILLS,
        &decision("D-0001", "amended: 2026-12-21\n", "Amounts are in mills."),
    );
    repository.write(GATE, &gate("2026-12-21"));
    let output = repository.amendments(&base, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn a_revision_that_git_cannot_read_stops_the_review_with_2() {
    let repository = Repository::new("missing", "sha256");
    on_a_branch(&repository);
    let output = repository.amendments("no-such-branch", "");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("cannot read the decisions at `no-such-branch`"),
        "{output:?}"
    );
}

#[test]
fn a_directory_that_is_not_a_repository_stops_the_review_with_2() {
    let repository = Repository::new("not-a-repository", "sha256");
    fs::remove_dir_all(repository.root.join(".git")).unwrap();
    let output = repository.amendments("main", "");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("not in a git repository") || said.contains("not its top"),
        "{said}"
    );
}
