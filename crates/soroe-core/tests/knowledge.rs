#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use soroe_core::application::{self, Report};
use soroe_core::infrastructure::KnowledgeFiles;

const SCOPE_ROOT: &str = "docs/scopes/cross-cutting.md";
const SCOPE_BILLING: &str = "docs/scopes/billing.md";
const CENTS: &str = "docs/decisions/D-0001-amounts-in-cents.md";
const OFFSET: &str = "docs/decisions/D-0002-offset-pagination.md";
const CURSOR: &str = "docs/decisions/D-0003-cursor-pagination.md";
const NO_CACHE: &str = "docs/decisions/D-0004-no-cache-before-a-measurement.md";
const GATE_MONEY: &str = "docs/gates/no-float-money.md";
const GATE_CURSOR: &str = "docs/gates/cursor-only.md";
const TICKET_REFUND: &str = "docs/tickets/T-0001-refund-in-cents.md";
const TICKET_EXPORT: &str = "docs/tickets/T-0002-export-the-ledger.md";
const TICKET_BODY: &str = "\n## Goal\n\nText.\n\n## Done when\n\nText.\n";

const BODY: &str = "\n## Decision\n\nText.\n\n## Why\n\nText.\n\n## Check\n\nText.\n";

struct Repo {
    root: PathBuf,
}

impl Repo {
    fn valid(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("soroe-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let repo = Self { root };
        repo.write(
            SCOPE_ROOT,
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        repo.write(
            SCOPE_BILLING,
            "---\nid: billing\ntitle: Billing\nowners: [karim]\npaths: [\"billing/**\"]\ninherits: cross-cutting\n---\n",
        );
        repo.write(
            CENTS,
            &decision("D-0001", "accepted", "billing", "stated", ""),
        );
        repo.write(
            OFFSET,
            &decision("D-0002", "replaced", "cross-cutting", "stated", ""),
        );
        repo.write(
            CURSOR,
            &decision(
                "D-0003",
                "accepted",
                "cross-cutting",
                "observed",
                "replaces: [D-0002]\n",
            ),
        );
        repo.write(
            NO_CACHE,
            &decision("D-0004", "proposed", "cross-cutting", "inferred", ""),
        );
        repo.write(
            GATE_MONEY,
            &gate("no-float-money", "[D-0001]", "2026-11-12"),
        );
        repo.write(GATE_CURSOR, &gate("cursor-only", "[D-0003]", "never"));
        repo.write(
            TICKET_REFUND,
            &ticket("T-0001", "in-progress", "decisions: [D-0001]\n"),
        );
        repo.write(
            TICKET_EXPORT,
            &ticket("T-0002", "todo", "after: [T-0001]\n"),
        );
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn edit(&self, path: &str, from: &str, to: &str) {
        let absolute = self.root.join(path);
        let text = fs::read_to_string(&absolute).unwrap();
        assert!(text.contains(from), "`{from}` is not in {path}");
        fs::write(absolute, text.replacen(from, to, 1)).unwrap();
    }

    fn check(&self) -> Report {
        application::check(&KnowledgeFiles::at(&self.root)).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn decision(id: &str, status: &str, scope: &str, origin: &str, extra: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: A title\nstatus: {status}\nscope: {scope}\norigin: {origin}\ndate: 2026-12-20\n{extra}---\n{BODY}"
    )
}

fn ticket(id: &str, status: &str, extra: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: A ticket\nstatus: {status}\nscope: billing\ndate: 2026-12-21\n{extra}---\n{TICKET_BODY}"
    )
}

fn gate(id: &str, enforces: &str, proven: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: A gate\nenforces: {enforces}\ncommand: cargo test\nproven: {proven}\n---\n"
    )
}

fn expect_finding(name: &str, break_it: impl FnOnce(&Repo), path: &str, message: &str) {
    let repo = Repo::valid(name);
    break_it(&repo);
    let report = repo.check();
    let found = report
        .findings
        .iter()
        .any(|finding| finding.path == Path::new(path) && finding.message.contains(message));
    assert!(
        found,
        "{name}: expected `{message}` on {path}, got {:#?}",
        report.findings
    );
}

#[test]
fn valid_knowledge_is_clean() {
    let repo = Repo::valid("valid");
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    assert_eq!(
        (
            report.knowledge.decisions().count(),
            report.knowledge.scopes().count(),
            report.knowledge.gates().count(),
            report.knowledge.tickets().count()
        ),
        (4, 2, 2, 2)
    );
    let unenforced: Vec<&str> = report
        .knowledge
        .decisions_without_gate()
        .iter()
        .map(|decision| decision.id.as_str())
        .collect();
    assert_eq!(unenforced, ["D-0004"], "a replaced decision needs no gate");
    let unproven: Vec<&str> = report
        .knowledge
        .gates_never_seen_failing()
        .iter()
        .map(|gate| gate.id.as_str())
        .collect();
    assert_eq!(unproven, ["cursor-only"]);
}

#[test]
fn a_finding_says_where_the_problem_is() {
    let repo = Repo::valid("location");
    repo.edit(CENTS, "status: accepted", "status: done");
    let report = repo.check();
    assert_eq!(report.findings.len(), 1, "{:#?}", report.findings);
    let finding = &report.findings[0];
    assert_eq!(finding.path, Path::new(CENTS));
    assert_eq!(finding.line, 4);
    assert_eq!(
        finding.to_string(),
        format!("{CENTS}:4: unknown status `done`: use proposed, accepted, replaced or rejected")
    );
}

#[test]
fn one_run_reports_every_problem() {
    let repo = Repo::valid("every-problem");
    repo.edit(CENTS, "status: accepted", "status: done");
    repo.edit(CENTS, "origin: stated", "origin: guessed");
    repo.edit(GATE_CURSOR, "proven: never", "proven: yesterday");
    assert_eq!(repo.check().findings.len(), 3);
}

#[test]
fn refuses_broken_files() {
    expect_finding(
        "silent-yaml",
        |repo| {
            repo.edit(
                CENTS,
                "title: A title",
                "title: Use when: money is involved",
            )
        },
        CENTS,
        "double quotes",
    );
    expect_finding(
        "no-front-matter",
        |repo| repo.write(CENTS, "# Amounts in cents\n"),
        CENTS,
        "must start with a `---` line",
    );
    expect_finding(
        "unknown-key",
        |repo| repo.edit(CENTS, "date: 2026-12-20", "date: 2026-12-20\nowner: ana"),
        CENTS,
        "unknown key `owner`",
    );
    expect_finding(
        "readme-among-knowledge",
        |repo| repo.write("docs/decisions/README.md", "# Decisions\n"),
        "docs/decisions/README.md",
        "must start with a `---` line",
    );
    expect_finding(
        "not-markdown",
        |repo| repo.write("docs/decisions/notes.txt", "notes"),
        "docs/decisions/notes.txt",
        "only Markdown knowledge files",
    );
    expect_finding(
        "no-scope-folder",
        |repo| fs::remove_dir_all(repo.root.join("docs/scopes")).unwrap(),
        "docs/scopes",
        "this repository is not set up for soroe: run `soroe init --owner <login>`",
    );
    expect_finding(
        "no-scope-file",
        |repo| {
            fs::remove_dir_all(repo.root.join("docs/scopes")).unwrap();
            repo.write("docs/scopes/.gitkeep", "");
        },
        "docs/scopes",
        "is not set up for soroe",
    );
    expect_finding(
        "owner-with-an-at-sign",
        |repo| {
            repo.edit(
                SCOPE_BILLING,
                "owners: [karim]",
                "owners: [karim, \"@ana\"]",
            )
        },
        SCOPE_BILLING,
        "`@ana` is not an owner: write the login without `@`, as `ana`",
    );
}

#[test]
fn something_of_another_kind_in_the_place_of_a_knowledge_folder_is_a_problem() {
    for folder in [
        "docs/decisions",
        "docs/gates",
        "docs/tickets",
        "docs/scopes",
    ] {
        expect_finding(
            &format!("file-for-{}", folder.replace('/', "-")),
            |repo| {
                fs::remove_dir_all(repo.root.join(folder)).unwrap();
                fs::write(repo.root.join(folder), "").unwrap();
            },
            folder,
            "this is not a folder, or something on its way is not one",
        );
    }
}

#[cfg(unix)]
#[test]
fn a_dangling_link_in_the_place_of_a_knowledge_folder_is_a_problem() {
    for folder in [
        "docs/decisions",
        "docs/gates",
        "docs/tickets",
        "docs/scopes",
    ] {
        expect_finding(
            &format!("dangling-{}", folder.replace('/', "-")),
            |repo| {
                fs::remove_dir_all(repo.root.join(folder)).unwrap();
                std::os::unix::fs::symlink("nowhere", repo.root.join(folder)).unwrap();
            },
            folder,
            "this is not a folder, or something on its way is not one",
        );
    }
}

#[test]
fn an_absent_knowledge_folder_reads_as_an_empty_one_where_a_scope_is_written() {
    let repo = Repo::valid("absent-folders");
    for folder in ["docs/decisions", "docs/gates", "docs/tickets"] {
        fs::remove_dir_all(repo.root.join(folder)).unwrap();
    }
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    assert_eq!(report.knowledge.scopes().count(), 2);
    let empty = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("soroe-{}-nothing-at-all", std::process::id()));
    fs::create_dir_all(&empty).unwrap();
    let report = application::check(&KnowledgeFiles::at(&empty)).unwrap();
    let _ = fs::remove_dir_all(&empty);
    assert_eq!(report.findings.len(), 1, "{:#?}", report.findings);
    assert!(report.findings[0].is_not_set_up());
}

#[test]
fn a_hidden_file_among_the_knowledge_is_no_knowledge_and_no_problem() {
    let repo = Repo::valid("hidden-files");
    for path in [
        "docs/decisions/.DS_Store",
        "docs/scopes/.billing.md.swp",
        "docs/gates/.gitkeep",
        "docs/tickets/.T-0001-refund-in-cents.md",
    ] {
        repo.write(path, "not knowledge");
    }
    let report = application::check(&KnowledgeFiles::at(&repo.root)).unwrap();
    assert!(report.is_clean(), "{:#?}", report.findings);
}

#[test]
fn refuses_incomplete_decisions() {
    expect_finding(
        "missing-origin",
        |repo| repo.edit(CENTS, "origin: stated\n", ""),
        CENTS,
        "the key `origin` is missing",
    );
    expect_finding(
        "unknown-origin",
        |repo| repo.edit(CENTS, "origin: stated", "origin: guessed"),
        CENTS,
        "unknown origin `guessed`",
    );
    expect_finding(
        "bad-date",
        |repo| repo.edit(CENTS, "date: 2026-12-20", "date: 20/12/2026"),
        CENTS,
        "is not a date",
    );
    expect_finding(
        "id-and-name-differ",
        |repo| repo.edit(CENTS, "id: D-0001", "id: D-0009"),
        CENTS,
        "the file name says `D-0001`",
    );
    expect_finding(
        "bad-file-name",
        |repo| {
            repo.write(
                "docs/decisions/cents.md",
                &decision("D-0005", "accepted", "billing", "stated", ""),
            )
        },
        "docs/decisions/cents.md",
        "name a decision file",
    );
    expect_finding(
        "duplicate-id",
        |repo| {
            repo.write(
                "docs/decisions/D-0001-again.md",
                &decision("D-0001", "accepted", "billing", "stated", ""),
            )
        },
        CENTS,
        "is already used by",
    );
    expect_finding(
        "missing-section",
        |repo| repo.edit(CENTS, "## Why", "## Rationale"),
        CENTS,
        "the body has no `## Why` section",
    );
    expect_finding(
        "list-for-a-scalar",
        |repo| repo.edit(CENTS, "scope: billing", "scope: [billing]"),
        CENTS,
        "`scope` takes one value",
    );
    expect_finding(
        "scalar-for-a-list",
        |repo| repo.edit(CURSOR, "replaces: [D-0002]", "replaces: D-0002"),
        CURSOR,
        "`replaces` takes a list",
    );
}

#[test]
fn refuses_decisions_that_do_not_hold_together() {
    expect_finding(
        "unknown-scope",
        |repo| repo.edit(CENTS, "scope: billing", "scope: invoicing"),
        CENTS,
        "`invoicing` is not a scope",
    );
    expect_finding(
        "replaces-nothing",
        |repo| repo.edit(CURSOR, "[D-0002]", "[D-0042]"),
        CURSOR,
        "it replaces `D-0042`, which does not exist",
    );
    expect_finding(
        "replaces-itself",
        |repo| repo.edit(CURSOR, "[D-0002]", "[D-0002, D-0003]"),
        CURSOR,
        "cannot replace itself",
    );
    expect_finding(
        "replaced-but-still-accepted",
        |repo| repo.edit(OFFSET, "status: replaced", "status: accepted"),
        OFFSET,
        "set its status to `replaced`",
    );
    expect_finding(
        "replaced-by-nothing",
        |repo| repo.edit(NO_CACHE, "status: proposed", "status: replaced"),
        NO_CACHE,
        "no accepted decision replaces it",
    );
    expect_finding(
        "amended-is-not-a-day",
        |repo| {
            repo.edit(
                CENTS,
                "date: 2026-12-20\n",
                "date: 2026-12-20\namended: soon\n",
            )
        },
        CENTS,
        "`soon` is not a date: write YYYY-MM-DD",
    );
    expect_finding(
        "a-day-that-the-calendar-lacks",
        |repo| repo.edit(CENTS, "date: 2026-12-20\n", "date: 2026-02-30\n"),
        CENTS,
        "`2026-02-30` is not a date: write YYYY-MM-DD, a day that exists in the calendar",
    );
    expect_finding(
        "amended-before-written",
        |repo| {
            repo.edit(
                CENTS,
                "date: 2026-12-20\n",
                "date: 2026-12-20\namended: 2026-12-19\n",
            )
        },
        CENTS,
        "it is amended on 2026-12-19, earlier than 2026-12-20, the `date` on which it was written",
    );
    expect_finding(
        "replaced-by-a-proposal-only",
        |repo| repo.edit(CURSOR, "status: accepted", "status: proposed"),
        OFFSET,
        "no accepted decision replaces it",
    );
}

#[test]
fn refuses_scopes_without_authority() {
    expect_finding(
        "no-owner",
        |repo| repo.edit(SCOPE_BILLING, "owners: [karim]", "owners: []"),
        SCOPE_BILLING,
        "`owners` needs at least one item",
    );
    expect_finding(
        "no-path",
        |repo| repo.edit(SCOPE_BILLING, "paths: [\"billing/**\"]\n", ""),
        SCOPE_BILLING,
        "the key `paths` is missing",
    );
    expect_finding(
        "unknown-parent",
        |repo| {
            repo.edit(
                SCOPE_BILLING,
                "inherits: cross-cutting",
                "inherits: finance",
            )
        },
        SCOPE_BILLING,
        "`finance`, which is not a scope",
    );
    expect_finding(
        "inheritance-loop",
        |repo| {
            repo.edit(
                SCOPE_ROOT,
                "paths: [\"**\"]",
                "paths: [\"**\"]\ninherits: billing",
            )
        },
        SCOPE_ROOT,
        "loops back on itself",
    );
}

#[test]
fn a_broken_file_is_reported_once() {
    for (name, path, from, to) in [
        (
            "broken-scope",
            SCOPE_BILLING,
            "owners: [karim]",
            "owners: []",
        ),
        (
            "broken-parent-scope",
            SCOPE_ROOT,
            "title: Cross-cutting",
            "title: A: B",
        ),
        ("broken-decision", CENTS, "status: accepted", "status: done"),
        (
            "broken-replaced-decision",
            OFFSET,
            "date: 2026-12-20",
            "date: today",
        ),
    ] {
        let repo = Repo::valid(name);
        repo.edit(path, from, to);
        let report = repo.check();
        assert_eq!(report.findings.len(), 1, "{name}: {:#?}", report.findings);
        assert_eq!(report.findings[0].path, Path::new(path), "{name}");
    }
}

#[test]
fn refuses_gates_that_enforce_nothing() {
    expect_finding(
        "enforces-nothing",
        |repo| repo.edit(GATE_MONEY, "enforces: [D-0001]", "enforces: []"),
        GATE_MONEY,
        "`enforces` needs at least one item",
    );
    expect_finding(
        "enforces-unknown",
        |repo| repo.edit(GATE_MONEY, "[D-0001]", "[D-0042]"),
        GATE_MONEY,
        "it enforces `D-0042`, which does not exist",
    );
    expect_finding(
        "orphan-gate",
        |repo| repo.edit(GATE_MONEY, "[D-0001]", "[D-0002]"),
        GATE_MONEY,
        "an orphan gate",
    );
    expect_finding(
        "proof-is-not-a-date",
        |repo| repo.edit(GATE_CURSOR, "proven: never", "proven: yesterday"),
        GATE_CURSOR,
        "`yesterday` is not a date",
    );
    expect_finding(
        "proven-before-an-amendment",
        |repo| {
            repo.edit(
                CENTS,
                "date: 2026-12-20\n",
                "date: 2026-12-20\namended: 2026-12-21\n",
            )
        },
        GATE_MONEY,
        "it enforces D-0001, amended on 2026-12-21, but it was last seen failing on 2026-11-12",
    );
    expect_finding(
        "gate-id-and-name-differ",
        |repo| repo.edit(GATE_CURSOR, "id: cursor-only", "id: cursor"),
        GATE_CURSOR,
        "the file name says `cursor-only`",
    );
}

#[test]
fn refuses_tickets_that_do_not_hold_together() {
    expect_finding(
        "ticket-unknown-status",
        |repo| repo.edit(TICKET_REFUND, "status: in-progress", "status: doing"),
        TICKET_REFUND,
        "unknown status `doing`: use todo, in-progress, needs-human, done or abandoned",
    );
    expect_finding(
        "ticket-unknown-scope",
        |repo| repo.edit(TICKET_REFUND, "scope: billing", "scope: invoicing"),
        TICKET_REFUND,
        "`invoicing` is not a scope",
    );
    expect_finding(
        "ticket-unknown-decision",
        |repo| repo.edit(TICKET_REFUND, "[D-0001]", "[D-0042]"),
        TICKET_REFUND,
        "it names `D-0042`, which does not exist",
    );
    expect_finding(
        "ticket-after-nothing",
        |repo| repo.edit(TICKET_EXPORT, "[T-0001]", "[T-0042]"),
        TICKET_EXPORT,
        "it comes after `T-0042`, which does not exist",
    );
    expect_finding(
        "ticket-after-itself",
        |repo| repo.edit(TICKET_EXPORT, "[T-0001]", "[T-0002]"),
        TICKET_EXPORT,
        "a ticket cannot come after itself",
    );
    expect_finding(
        "ticket-without-goal",
        |repo| repo.edit(TICKET_REFUND, "## Goal", "## Context"),
        TICKET_REFUND,
        "the body has no `## Goal` section",
    );
    expect_finding(
        "ticket-with-empty-goal",
        |repo| repo.edit(TICKET_REFUND, "## Goal\n\nText.\n", "## Goal\n\n"),
        TICKET_REFUND,
        "the `## Goal` section is empty",
    );
    expect_finding(
        "ticket-with-a-goal-that-reads-as-a-heading",
        |repo| {
            repo.edit(
                TICKET_REFUND,
                "## Goal\n\nText.\n",
                "## Goal\n\n## Done when\n",
            )
        },
        TICKET_REFUND,
        "the `## Goal` section is empty",
    );
    expect_finding(
        "ticket-with-empty-done-when",
        |repo| {
            repo.edit(
                TICKET_REFUND,
                "## Done when\n\nText.\n",
                "## Done when\n\n  \n",
            )
        },
        TICKET_REFUND,
        "the `## Done when` section is empty",
    );
    expect_finding(
        "ticket-abandoned-with-an-empty-reason",
        |repo| {
            repo.edit(TICKET_EXPORT, "status: todo", "status: abandoned");
            repo.edit(
                TICKET_EXPORT,
                "## Done when\n\nText.\n",
                "## Done when\n\nText.\n\n## Why abandoned\n\n## Notes\n\nKept.\n",
            );
        },
        TICKET_EXPORT,
        "the `## Why abandoned` section is empty",
    );
    expect_finding(
        "ticket-abandoned-without-reason",
        |repo| repo.edit(TICKET_EXPORT, "status: todo", "status: abandoned"),
        TICKET_EXPORT,
        "the body has no `## Why abandoned` section",
    );
    expect_finding(
        "ticket-badly-named",
        |repo| repo.write("docs/tickets/refund.md", &ticket("T-0003", "todo", "")),
        "docs/tickets/refund.md",
        "name a ticket file `T-0000-short-title.md`",
    );
}

#[test]
fn a_heading_written_twice_is_refused_on_its_second_line() {
    let repo = Repo::valid("repeated-heading");
    repo.edit(
        CENTS,
        "## Check\n\nText.\n",
        "## Check\n\nText.\n\n## Decision\n\nAmounts may be floats.\n",
    );
    repo.edit(
        TICKET_REFUND,
        "## Done when\n",
        "## Goal\n\nAnother goal.\n\n## Done when\n",
    );
    repo.write(
        GATE_CURSOR,
        &format!(
            "{}\n## Proof\n\nSeen failing.\n\n```\n## Proof\n```\n\n## Proof\n\nNot seen.\n",
            gate("cursor-only", "[D-0003]", "never")
        ),
    );
    let report = repo.check();
    let lines: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
    assert_eq!(
        lines,
        [
            format!(
                "{CENTS}:22: the heading `## Decision` is already on line 10: soroe reads one section of each title and a reader cannot tell which, so keep one and merge the other into it"
            ),
            format!(
                "{GATE_CURSOR}:17: the heading `## Proof` is already on line 9: soroe reads one section of each title and a reader cannot tell which, so keep one and merge the other into it"
            ),
            format!(
                "{TICKET_REFUND}:14: the heading `## Goal` is already on line 10: soroe reads one section of each title and a reader cannot tell which, so keep one and merge the other into it"
            ),
        ]
    );
}

#[test]
fn an_empty_section_is_reported_on_its_heading() {
    let repo = Repo::valid("empty-section-line");
    repo.edit(TICKET_REFUND, "## Goal\n\nText.\n", "## Goal\n\n");
    let report = repo.check();
    let lines: Vec<usize> = report
        .findings
        .iter()
        .filter(|finding| finding.path == Path::new(TICKET_REFUND))
        .map(|finding| finding.line)
        .collect();
    assert_eq!(lines, [10], "{:#?}", report.findings);
}

#[test]
fn a_repository_without_tickets_is_still_clean() {
    let repo = Repo::valid("no-tickets");
    fs::remove_dir_all(repo.root.join("docs/tickets")).unwrap();
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    assert_eq!(report.knowledge.tickets().count(), 0);
}

#[test]
fn a_path_pattern_that_cannot_be_read_is_reported_on_the_line_of_paths() {
    let repo = Repo::valid("unreadable-pattern");
    repo.edit(
        SCOPE_BILLING,
        "paths: [\"billing/**\"]",
        "paths: [\"billing/**\", \"src/?.rs\"]",
    );
    let report = repo.check();
    let findings: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
    assert_eq!(
        findings,
        [format!(
            "{SCOPE_BILLING}:5: `src/?.rs` is not a path pattern: `?` is not allowed; {}",
            soroe_core::domain::PathPattern::SYNTAX
        )]
    );
}

#[test]
fn a_path_pattern_with_a_trailing_slash_is_refused() {
    expect_finding(
        "trailing-slash-pattern",
        |repo| repo.edit(SCOPE_BILLING, "\"billing/**\"", "\"billing/\""),
        SCOPE_BILLING,
        "write `<directory>/**` for everything under a directory",
    );
}

#[test]
fn every_path_pattern_that_cannot_be_read_is_reported() {
    let repo = Repo::valid("two-unreadable-patterns");
    repo.edit(
        SCOPE_BILLING,
        "paths: [\"billing/**\"]",
        "paths: [\"docs/\", \"a/**.rs\", \"{x}\"]",
    );
    let report = repo.check();
    let findings: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
    assert_eq!(findings.len(), 3, "{findings:#?}");
    for pattern in ["docs/", "a/**.rs", "{x}"] {
        let expected = format!("`{pattern}` is not a path pattern");
        assert!(
            findings.iter().any(|finding| finding.contains(&expected)),
            "{pattern}: {findings:#?}"
        );
    }
}

#[test]
fn a_path_pattern_with_surrounding_whitespace_is_refused() {
    expect_finding(
        "whitespace-pattern",
        |repo| {
            repo.edit(
                SCOPE_BILLING,
                "\"billing/**\"",
                "\"billing/**\", \"docs/*.md \"",
            )
        },
        SCOPE_BILLING,
        "starts or ends with whitespace",
    );
}

#[test]
fn an_amended_decision_keeps_its_day_and_is_reported_on_that_line() {
    let repo = Repo::valid("amended-day");
    repo.edit(
        CENTS,
        "date: 2026-12-20\n",
        "date: 2026-12-20\namended: 2026-12-21\n",
    );
    repo.edit(GATE_MONEY, "proven: 2026-11-12", "proven: 2026-12-21");
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    let cents = report
        .knowledge
        .decisions()
        .find(|decision| decision.id.as_str() == "D-0001")
        .unwrap();
    assert_eq!(
        cents.amended.as_ref().map(ToString::to_string).as_deref(),
        Some("2026-12-21")
    );
    repo.edit(GATE_MONEY, "proven: 2026-12-21", "proven: 2026-12-20");
    let report = repo.check();
    let lines: Vec<String> = report.findings.iter().map(ToString::to_string).collect();
    assert_eq!(
        lines,
        [
            "docs/gates/no-float-money.md:6: it enforces D-0001, amended on 2026-12-21, but it was last seen failing on 2026-12-20: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)"
        ]
    );
}

#[test]
fn a_decision_keeps_the_text_of_its_three_sections() {
    let repo = Repo::valid("decision-text");
    repo.write(
        CENTS,
        "---\nid: D-0001\ntitle: Amounts in cents\nstatus: accepted\nscope: billing\norigin: stated\ndate: 2026-12-20\n---\n\n# D-0001: Amounts in cents\n\n## Decision\n\nAmounts are integers.\n\nThey count cents.\n\n## Why\n\n<!-- a note for reviewers -->\nFloats round.\n\n## Check\n\n```rust\n## not a heading\n```\n",
    );
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    let decision = report
        .knowledge
        .decisions()
        .find(|decision| decision.id.as_str() == "D-0001")
        .unwrap();
    assert_eq!(
        decision.text.decision,
        "Amounts are integers.\n\nThey count cents."
    );
    assert_eq!(decision.text.why, "Floats round.");
    assert_eq!(decision.text.check, "```rust\n## not a heading\n```");
}

#[test]
fn a_ticket_keeps_its_goal_and_its_conditions() {
    let repo = Repo::valid("ticket-text");
    repo.write(
        TICKET_REFUND,
        "---\nid: T-0001\ntitle: Refunds\nstatus: todo\nscope: billing\ndate: 2026-12-21\n---\n\n# T-0001: Refunds\n\n## Goal\n\nRefund a payment.\n\nIn cents.\n\n## Done when\n\n- A refund is written\n  in cents.\n- It is checked.\n",
    );
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    let ticket = report
        .knowledge
        .tickets()
        .find(|ticket| ticket.id.as_str() == "T-0001")
        .unwrap();
    assert_eq!(ticket.text.goal, "Refund a payment.\n\nIn cents.");
    assert_eq!(
        ticket.text.done_when,
        ["A refund is written in cents.", "It is checked."]
    );
}

#[test]
fn a_reason_written_by_hand_as_a_bullet_is_read_without_it() {
    let repo = Repo::valid("ticket-reason-bullet");
    repo.write(
        TICKET_REFUND,
        "---\nid: T-0001\ntitle: Refunds\nstatus: abandoned\nscope: billing\ndate: 2026-12-21\n---\n\n# T-0001: Refunds\n\n## Goal\n\nRefund a payment.\n\n## Done when\n\n- A refund is written.\n\n## Why abandoned\n\n- Superseded by T-0002.\n\nToo costly.\n",
    );
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    let ticket = report
        .knowledge
        .tickets()
        .find(|ticket| ticket.id.as_str() == "T-0001")
        .unwrap();
    let reasons: Vec<String> = ticket
        .abandoned_for
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(reasons, ["Superseded by T-0002.", "Too costly."]);
}

#[test]
fn an_empty_bullet_under_why_abandoned_is_not_a_reason() {
    let repo = Repo::valid("ticket-reason-empty-bullet");
    repo.write(
        TICKET_REFUND,
        "---\nid: T-0001\ntitle: Refunds\nstatus: abandoned\nscope: billing\ndate: 2026-12-21\n---\n\n# T-0001: Refunds\n\n## Goal\n\nRefund a payment.\n\n## Done when\n\n- A refund is written.\n\n## Why abandoned\n\n- \n-\n* \n*\n+ \n+\n- Too costly.\n",
    );
    let report = repo.check();
    assert!(report.is_clean(), "{:#?}", report.findings);
    let ticket = report
        .knowledge
        .tickets()
        .find(|ticket| ticket.id.as_str() == "T-0001")
        .unwrap();
    let reasons: Vec<String> = ticket
        .abandoned_for
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(reasons, ["Too costly."]);
}
