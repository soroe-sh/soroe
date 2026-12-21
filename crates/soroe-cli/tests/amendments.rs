#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::{self, Write};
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
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "maintenance.auto")
            .env("GIT_CONFIG_VALUE_0", "false")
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
        unless_the_reader_left(
            child
                .stdin
                .take()
                .unwrap()
                .write_all(description.as_bytes()),
        );
        child.wait_with_output().unwrap()
    }
}

fn unless_the_reader_left(written: io::Result<()>) {
    if let Err(error) = written {
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe, "{error}");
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
    gate_with_proof(proven, "Text.")
}

fn gate_with_proof(proven: &str, proof: &str) -> String {
    format!(
        "---\nid: no-float-money\ntitle: No float money\nenforces: [D-0001]\ncommand: cargo test\nproven: {proven}\n---\n\n## What it checks\n\nText.\n\n## Proof\n\n{proof}\n"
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
            "{CENTS}:1: D-0001 is on the main branch and its `## Decision` section differs from the one at {base}, so this change amends it: record the day of the amendment in an `amended` key (D-0042)\n{GATE}:6: it enforces D-0001, which this change amends, but its `proven` day and its `## Proof` section are those it had before, so its proof is the one of the main branch: inject a violation of the amended rule, watch the gate fail, and record that day in `proven` and the violation under `## Proof` (D-0005, D-0042)\n\nsoroe: 2 problems in 2 files\n"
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
        "soroe amendments: D-0001 is amended, dated and named, and its gates are proven again\n"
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
        stdout(&output).contains("soroe: 3 problems in 2 files"),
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
fn a_change_that_repairs_the_main_branch_passes_and_names_what_was_not_compared() {
    const TWIN: &str = "docs/decisions/D-0001-refunds-in-full.md";
    const BROKEN_GATE: &str = "docs/gates/refunds.md";
    let repository = Repository::new("repairs", "sha256");
    repository.write(TWIN, &decision("D-0001", "", "Refunds are in full."));
    repository.write(BROKEN_GATE, "# Refunds\n");
    repository.write("docs/decisions/notes.md", "# Notes\n");
    repository.write("docs/decisions/.hidden.md", "# Hidden\n");
    repository.commit("Merge two decisions with one id");
    let base = on_a_branch(&repository);
    for path in [TWIN, BROKEN_GATE, "docs/decisions/notes.md"] {
        fs::remove_file(repository.root.join(path)).unwrap();
    }
    repository.write(FRESH, &decision("D-0002", "", "Refunds are in full."));
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let said = stdout(&output);
    assert!(
        said.contains("amends no decision of the main branch"),
        "{said}"
    );
    for expected in [
        format!("not compared: {CENTS} at main: the id `D-0001` is used by another file too"),
        format!("not compared: {TWIN} at main: the id `D-0001` is used by another file too"),
        "not compared: docs/decisions/notes.md at main: line 1: ".to_string(),
        format!("not compared: {BROKEN_GATE} at main: line 1: "),
    ] {
        assert!(said.contains(&expected), "{expected}\n{said}");
    }
    assert!(!said.contains(".hidden.md"), "{said}");
}

#[test]
fn a_broken_file_on_main_hides_no_amendment_of_another_decision() {
    let repository = Repository::new("broken-beside", "sha256");
    repository.write("docs/decisions/notes.md", "# Notes\n");
    repository.commit("Break the knowledge");
    let base = on_a_branch(&repository);
    let unrepaired = repository.amendments(&base, NAMING_NONE);
    assert_eq!(unrepaired.status.code(), Some(1), "{unrepaired:?}");
    fs::remove_file(repository.root.join("docs/decisions/notes.md")).unwrap();
    repository.write(CENTS, &decision("D-0001", "", "Amounts are in mills."));
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let said = stdout(&output);
    assert!(said.contains("record the day of the amendment"), "{said}");
    assert!(
        said.contains("not compared: docs/decisions/notes.md at main"),
        "{said}"
    );
}

#[test]
fn a_revision_that_git_could_read_as_an_option_stops_the_review_with_2() {
    let repository = Repository::new("option", "sha256");
    on_a_branch(&repository);
    let output = repository.amendments("--output=x", "");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(
            "cannot read the decisions at `--output=x`: it starts with `-`, which git could read as an option"
        ),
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

const MILLS_DATED: &str = "amended: 2026-12-21\n";

fn amend_to_mills(repository: &Repository, path: &str) {
    repository.write(
        path,
        &decision("D-0001", MILLS_DATED, "Amounts are in mills."),
    );
}

#[test]
fn a_second_decision_section_is_refused_at_the_head() {
    let repository = Repository::new("second-section", "sha256");
    let base = on_a_branch(&repository);
    let text = fs::read_to_string(repository.root.join(CENTS)).unwrap();
    repository.write(
        CENTS,
        &format!("{text}\n## Decision\n\nAmounts may be floats.\n"),
    );
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout(&output).starts_with(&format!(
            "{CENTS}:22: the heading `## Decision` is already on line 10"
        )),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_second_decision_section_on_main_is_part_of_its_rule() {
    let repository = Repository::new("second-section-on-main", "sha256");
    let text = fs::read_to_string(repository.root.join(CENTS)).unwrap();
    repository.write(
        CENTS,
        &format!("{text}\n## Decision\n\nAmounts may be floats.\n"),
    );
    repository.commit("Hide a second rule");
    let base = on_a_branch(&repository);
    repository.write(CENTS, &decision("D-0001", "", "Amounts are in cents."));
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout(&output).contains("so this change amends it: record the day"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_gate_whose_proof_is_the_one_of_main_is_not_proven_again() {
    let repository = Repository::new("backdated", "sha256");
    repository.write(
        CENTS,
        &decision("D-0001", "", "Amounts are in cents.")
            .replace("date: 2026-12-01", "date: 2026-12-20"),
    );
    repository.write(GATE, &gate("2026-12-20"));
    repository.commit("Prove the gate on the day of the decision");
    let base = on_a_branch(&repository);
    repository.write(
        CENTS,
        &decision("D-0001", "amended: 2026-12-20\n", "Amounts are in mills.")
            .replace("date: 2026-12-01", "date: 2026-12-20"),
    );
    let output = repository.amendments(&base, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        stdout(&output),
        format!(
            "{GATE}:6: it enforces D-0001, which this change amends, but its `proven` day and its `## Proof` section are those it had before, so its proof is the one of the main branch: inject a violation of the amended rule, watch the gate fail, and record that day in `proven` and the violation under `## Proof` (D-0005, D-0042)\n\nsoroe: 1 problem in 1 file\n"
        )
    );

    repository.write(
        GATE,
        &gate_with_proof("2026-12-20", "A float amount in mills was refused."),
    );
    let output = repository.amendments(&base, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn a_decision_of_main_given_another_id_is_refused() {
    let repository = Repository::new("renumbered", "sha256");
    let base = on_a_branch(&repository);
    fs::remove_file(repository.root.join(CENTS)).unwrap();
    repository.write(
        "docs/decisions/D-0099-amounts-in-mills.md",
        &decision("D-0099", "", "Amounts are in mills."),
    );
    repository.write(GATE, &gate("2026-12-01").replace("[D-0001]", "[D-0099]"));
    let output = repository.amendments(&base, NAMING_NONE);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        stdout(&output),
        format!(
            "{CENTS}:2: D-0001 is on the main branch, but no decision file at the head has this id: a decision that reached the main branch is never deleted or given another id; amend it in place and keep its id, or keep its file with `status: replaced` and list D-0001 under `replaces` in the decision that takes over its subject (D-0042)\n\nsoroe: 1 problem in 1 file\n"
        )
    );
}

#[test]
fn a_stale_base_does_not_charge_the_change_with_what_main_amended_since() {
    let repository = Repository::new("stale-base", "sha256");
    let fork_point = on_a_branch(&repository);
    repository.write(FRESH, &decision("D-0002", "", "Refunds are whole."));
    repository.commit("Propose refunds in full");
    repository.git(&["switch", "-q", "main"]);
    amend_to_mills(&repository, CENTS);
    repository.write(GATE, &gate("2026-12-21"));
    repository.commit("Amend D-0001 to mills");
    repository.git(&["switch", "-q", "change"]);
    repository.git(&[
        "-c",
        "user.name=soroe test",
        "-c",
        "user.email=test@soroe.invalid",
        "merge",
        "-q",
        "--no-edit",
        "main",
    ]);
    let output = repository.amendments(&fork_point, NAMING_NONE);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        stdout(&output),
        "soroe amendments: this change amends no decision of the main branch\n"
    );
}

#[test]
fn a_change_stacked_on_an_amendment_amends_only_what_it_changes_again() {
    let repository = Repository::new("stacked", "sha256");
    on_a_branch(&repository);
    amend_to_mills(&repository, CENTS);
    repository.write(GATE, &gate("2026-12-21"));
    let lower = repository.commit("Amend D-0001 to mills");
    repository.git(&["switch", "-q", "-c", "upper"]);
    repository.write(FRESH, &decision("D-0002", "", "Refunds are whole."));
    let output = repository.amendments(&lower, NAMING_NONE);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        stdout(&output),
        "soroe amendments: this change amends no decision of the main branch\n"
    );

    repository.write(
        CENTS,
        &decision("D-0001", MILLS_DATED, "Amounts are in tenths of mills."),
    );
    let output = repository.amendments(&lower, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout(&output).contains("so its proof is the one at "),
        "{}",
        stdout(&output)
    );

    repository.write(
        GATE,
        &gate_with_proof("2026-12-21", "A float in tenths of mills was refused."),
    );
    let output = repository.amendments(&lower, NAMING_D_0001);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        stdout(&output),
        "soroe amendments: D-0001 is amended, dated and named, and its gates are proven again\n"
    );
}
