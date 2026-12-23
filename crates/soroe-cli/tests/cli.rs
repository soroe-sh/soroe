#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn soroe(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_soroe"))
        .args(arguments)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn repository() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn prints_its_version() {
    let output = soroe(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        format!("soroe {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn checks_this_repository() {
    let output = soroe(&["check", "--root", &repository()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(
        stdout(&output).contains("no problem"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn lists_the_gates_of_this_repository() {
    let output = soroe(&["gates", "--root", &repository()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(stdout(&output).starts_with("gate "), "{}", stdout(&output));
}

#[test]
fn shows_the_board_of_this_repository() {
    let output = soroe(&["board", "--root", &repository()]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(
        stdout(&output).starts_with("To do ("),
        "{}",
        stdout(&output)
    );
    assert!(stdout(&output).contains("T-0001"), "{}", stdout(&output));
}

#[test]
fn exits_with_1_when_the_knowledge_is_broken() {
    let empty = std::env::temp_dir().join(format!("soroe-cli-{}-empty", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let output = soroe(&["check", "--root", empty.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&empty);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains(
        "docs/scopes:1: no scope is written here, so this repository is not set up for soroe: run `soroe init --owner <login>`"
    ));
    assert!(stdout(&output).contains("1 problem in 1 file"));
}

#[test]
fn exits_with_2_when_the_repository_cannot_be_read() {
    let missing = std::env::temp_dir().join(format!("soroe-cli-{}-missing", std::process::id()));
    let output = soroe(&["check", "--root", missing.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("which does not exist"));
}

#[test]
fn exits_with_2_on_a_usage_error() {
    let output = soroe(&["deploy"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(
        errors.contains("unrecognized subcommand 'deploy'"),
        "{errors}"
    );
}

const EVERY_COMMAND: [&[&str]; 18] = [
    &[],
    &["init"],
    &["check"],
    &["gates"],
    &["board"],
    &["context"],
    &["intent"],
    &["amendments"],
    &["ticket"],
    &["ticket", "new"],
    &["ticket", "status"],
    &["mcp"],
    &["ui"],
    &["hook"],
    &["hook", "install"],
    &["hook", "uninstall"],
    &["hook", "claude-code"],
    &["hook", "git"],
];

const THE_TWO_ENTRY_POINTS: [&[&str]; 2] = [&["hook", "claude-code"], &["hook", "git"]];

const EVERY_LEAF_OF_HOOK: [&[&str]; 3] = [
    &["hook", "install", "claude-code"],
    &["hook", "install", "git"],
    &["hook", "uninstall", "git"],
];

#[test]
fn every_command_answers_help_on_standard_output() {
    for command in EVERY_COMMAND
        .iter()
        .chain(EVERY_LEAF_OF_HOOK.iter())
        .filter(|command| !THE_TWO_ENTRY_POINTS.contains(command))
    {
        for flag in ["--help", "-h"] {
            let mut arguments = command.to_vec();
            arguments.push(flag);
            let output = soroe(&arguments);
            assert_eq!(output.status.code(), Some(0), "{arguments:?}");
            assert!(stdout(&output).contains("Usage:"), "{arguments:?}");
            assert!(output.stderr.is_empty(), "{arguments:?}");
        }
    }
}

#[test]
fn the_word_help_shows_the_help_of_a_command() {
    for command in EVERY_COMMAND
        .iter()
        .skip(1)
        .chain(EVERY_LEAF_OF_HOOK.iter())
    {
        let mut arguments = vec!["help"];
        arguments.extend(command.iter());
        let output = soroe(&arguments);
        assert_eq!(output.status.code(), Some(0), "{arguments:?}");
        assert!(stdout(&output).contains("Usage:"), "{arguments:?}");
        if !THE_TWO_ENTRY_POINTS.contains(command) {
            let mut long = command.to_vec();
            long.push("--help");
            assert_eq!(stdout(&output), stdout(&soroe(&long)), "{arguments:?}");
        }
    }
}

#[test]
fn the_help_of_the_two_hook_entry_points_is_found_through_help_and_says_where() {
    let listing = stdout(&soroe(&["hook", "--help"]));
    for name in ["claude-code", "git"] {
        assert!(
            listing
                .lines()
                .any(|line| line.trim_start().starts_with(name)),
            "{name}: {listing}"
        );
    }
    for name in ["claude-code", "git"] {
        let by_help = soroe(&["help", "hook", name]);
        let by_word = soroe(&["hook", "help", name]);
        assert_eq!(by_help.status.code(), Some(0), "{name}");
        assert_eq!(stdout(&by_help), stdout(&by_word), "{name}");
        let text = stdout(&by_help);
        assert!(text.contains("reads no option"), "{text}");
        assert!(text.contains("they are not help"), "{text}");
        assert!(text.contains(&format!("soroe help hook {name}")), "{text}");
    }
}

#[test]
fn the_help_of_a_subcommand_is_reached_through_the_word_help() {
    let output = soroe(&["help", "ticket", "new"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        stdout(&output).contains("--done-when"),
        "{}",
        stdout(&output)
    );
    assert!(stdout(&output).contains("--root"), "{}", stdout(&output));
}

#[test]
fn the_top_level_help_lists_each_command_and_explains_the_root_and_the_exit_codes() {
    let output = soroe(&["--help"]);
    let text = stdout(&output);
    for name in [
        "init",
        "check",
        "gates",
        "board",
        "context",
        "intent",
        "amendments",
        "ticket",
        "mcp",
        "ui",
        "hook",
        "help",
    ] {
        assert!(
            text.lines().any(|line| line.trim_start().starts_with(name)),
            "{name}: {text}"
        );
    }
    assert!(text.contains("nearest one above it that holds an entry named `.git`"));
    assert!(text.contains("Exit codes: 0 when everything holds"));
}

#[test]
fn soroe_with_no_argument_prints_its_help_and_exits_with_0() {
    let output = soroe(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), stdout(&soroe(&["--help"])));
    assert!(output.stderr.is_empty());
}

#[test]
fn the_short_version_flag_prints_the_version() {
    let output = soroe(&["-V"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "soroe 0.0.0\n");
}

#[test]
fn a_mistyped_command_gets_a_suggestion_and_exits_with_2() {
    for (typed, meant) in [("chek", "check"), ("bord", "board"), ("gate", "gates")] {
        let output = soroe(&[typed]);
        assert_eq!(output.status.code(), Some(2), "{typed}");
        assert!(output.stdout.is_empty(), "{typed}");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(errors.contains(&format!("'{meant}'")), "{typed}: {errors}");
    }
    let output = soroe(&["ticket", "statsu"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("'status'"));
}

#[test]
fn a_mistyped_option_gets_a_suggestion_and_exits_with_2() {
    let output = soroe(&["check", "--rot", "/repo"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("'--root'"));
}

#[test]
fn an_option_given_twice_is_refused() {
    let output = soroe(&["check", "--root", "/a", "--root", "/b"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--root"));
}

#[test]
fn a_command_that_reads_no_root_refuses_one() {
    let output = soroe(&["intent", "--root", "/repo"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--root"));
}

#[test]
fn both_hook_commands_exit_with_0_on_arguments_the_parser_would_refuse() {
    for arguments in [
        &["hook", "claude-code", "--no-such-option"][..],
        &["hook", "claude-code", "--root", "/repo", "-x", "--"],
        &["hook", "claude-code", "-V"],
        &["hook", "git"],
        &["hook", "git", "commit-msg", "file"],
        &["hook", "git", "--no-such-option", "-x"],
        &["hook", "git", "prepare-commit-msg"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{arguments:?}");
    }
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_utf8_is_refused_with_2_and_does_not_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let not_utf8 = OsStr::from_bytes(&[0x66, 0xff, 0x6f]);
    let output = Command::new(env!("CARGO_BIN_EXE_soroe"))
        .args(["check", "--root"])
        .arg(not_utf8)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not UTF-8"));
    let hook = Command::new(env!("CARGO_BIN_EXE_soroe"))
        .args(["hook", "claude-code"])
        .arg(not_utf8)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(hook.status.code(), Some(0));
}

const COMPLETE_DESCRIPTION: &str = "\
## Intent

Refuse a pull request with no record.

## Decisions applied

D-0021

## Decisions amended

None.

## Options discarded

None.

## Choices made alone

None.

## Gates

All green.
";

fn soroe_reading(arguments: &[&str], standard_input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(standard_input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn exits_with_2_when_the_description_is_not_valid_utf8() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
        .arg("intent")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&[0xff, 0xfe, 0xfd])
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot read the description"));
}

#[test]
fn accepts_a_complete_intent_record() {
    let output = soroe_reading(&["intent"], COMPLETE_DESCRIPTION);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        "soroe intent: the intent record is complete\n"
    );
}

#[test]
fn refuses_a_description_with_a_missing_section() {
    let description = COMPLETE_DESCRIPTION.replace("## Gates\n\nAll green.\n", "");
    let output = soroe_reading(&["intent"], &description);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "soroe intent: section `Gates` is missing\n"
    );
}

#[test]
fn refuses_a_description_with_an_empty_section() {
    let description = COMPLETE_DESCRIPTION.replace("D-0021", "<!-- the ids -->");
    let output = soroe_reading(&["intent"], &description);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "soroe intent: section `Decisions applied` is empty\n"
    );
}

#[test]
fn refuses_an_empty_description_for_each_section_in_order() {
    let output = soroe_reading(&["intent"], "");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "\
soroe intent: section `Intent` is missing
soroe intent: section `Decisions applied` is missing
soroe intent: section `Decisions amended` is missing
soroe intent: section `Options discarded` is missing
soroe intent: section `Choices made alone` is missing
soroe intent: section `Gates` is missing
"
    );
}

#[test]
fn exits_with_2_when_intent_is_given_a_root() {
    let output = soroe(&["intent", "--root", "."]);
    assert_eq!(output.status.code(), Some(2));
}

struct Scratch {
    root: std::path::PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("soroe-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let scratch = Self { root };
        scratch.write(
            "docs/scopes/cross-cutting.md",
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        scratch.write(
            "docs/decisions/D-0001-one-write-path.md",
            "---\nid: D-0001\ntitle: One write path\nstatus: accepted\nscope: cross-cutting\norigin: stated\ndate: 2026-12-20\n---\n\n## Decision\n\nText.\n\n## Why\n\nText.\n\n## Check\n\nText.\n",
        );
        std::fs::create_dir_all(scratch.root.join("docs/gates")).unwrap();
        scratch.write(
            "docs/tickets/T-0001-first.md",
            &ticket_file("T-0001", "First", "done"),
        );
        scratch.write(
            "docs/tickets/T-0005-fifth.md",
            &ticket_file("T-0005", "Fifth", "todo"),
        );
        scratch
    }

    fn root(&self) -> &str {
        self.root.to_str().unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn ticket_files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.root.join("docs/tickets"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn soroe(&self, arguments: &[&str]) -> Output {
        let mut all = arguments.to_vec();
        all.extend(["--root", self.root()]);
        soroe(&all)
    }

    fn new_ticket(&self, extra: &[&str]) -> Output {
        let mut arguments = vec![
            "ticket",
            "new",
            "--title",
            "Write tickets: through the core",
            "--scope",
            "cross-cutting",
            "--goal",
            "Let soroe write tickets.",
            "--done-when",
            "One command creates a ticket.",
            "--done-when",
            "What it writes passes `soroe check`.",
        ];
        arguments.extend(extra);
        self.soroe(&arguments)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn ticket_file(id: &str, title: &str, status: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: {title}\nstatus: {status}\nscope: cross-cutting\ndate: 2026-12-20\n---\n\n# {id}: {title}\n\n## Goal\n\nText.\n\n## Done when\n\n- Text.\n"
    )
}

fn assert_clean(scratch: &Scratch) {
    let check = scratch.soroe(&["check"]);
    assert_eq!(check.status.code(), Some(0), "{}", stdout(&check));
}

#[test]
fn a_new_ticket_takes_the_number_after_the_highest_and_passes_the_check() {
    let scratch = Scratch::new("ticket-new");

    let output = scratch.new_ticket(&["--decisions", "D-0001", "--after", "T-0001,T-0005"]);

    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        format!(
            "soroe ticket: T-0006 created in {}\n",
            scratch
                .root
                .join("docs/tickets/T-0006-write-tickets-through-the-core.md")
                .display()
        )
    );
    let text = scratch.read("docs/tickets/T-0006-write-tickets-through-the-core.md");
    assert!(
        text.starts_with("---\nid: T-0006\ntitle: \"Write tickets: through the core\"\nstatus: todo\nscope: cross-cutting\ndate: "),
        "{text}"
    );
    assert!(
        text.contains("decisions: [D-0001]\nafter: [T-0001, T-0005]\n---\n"),
        "{text}"
    );
    assert!(
        text.ends_with("## Done when\n\n- One command creates a ticket.\n- What it writes passes `soroe check`.\n"),
        "{text}"
    );
    assert_clean(&scratch);
    let board = scratch.soroe(&["board"]);
    assert!(
        stdout(&board)
            .contains("To do (2)\n  T-0005  Fifth\n  T-0006  Write tickets: through the core\n"),
        "{}",
        stdout(&board)
    );
}

#[test]
fn a_new_ticket_pointing_at_what_does_not_exist_is_refused_and_not_written() {
    for (name, extra, message) in [
        (
            "unknown-scope",
            &["--scope", "invoicing"][..],
            "T-0006: `invoicing` is not a scope",
        ),
        (
            "unknown-decision",
            &["--decisions", "D-0042"],
            "T-0006: it names `D-0042`, which does not exist",
        ),
        (
            "unknown-after",
            &["--after", "T-0042"],
            "T-0006: it comes after `T-0042`, which does not exist",
        ),
    ] {
        let scratch = Scratch::new(name);
        let mut arguments = vec![
            "ticket",
            "new",
            "--title",
            "Refused",
            "--goal",
            "Nothing.",
            "--done-when",
            "Never.",
        ];
        if !extra.contains(&"--scope") {
            arguments.extend(["--scope", "cross-cutting"]);
        }
        arguments.extend(extra);

        let output = scratch.soroe(&arguments);

        assert_eq!(output.status.code(), Some(1), "{name}: {}", stdout(&output));
        assert!(
            stdout(&output).contains(message),
            "{name}: {}",
            stdout(&output)
        );
        assert_eq!(
            scratch.ticket_files(),
            ["T-0001-first.md", "T-0005-fifth.md"],
            "{name}"
        );
    }
}

#[test]
fn a_ticket_is_not_written_into_knowledge_that_has_problems() {
    let scratch = Scratch::new("unsound");
    scratch.write("docs/decisions/notes.txt", "notes");

    let output = scratch.new_ticket(&[]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("only Markdown knowledge files belong in this directory"),
        "{}",
        stdout(&output)
    );
    assert_eq!(
        scratch.ticket_files(),
        ["T-0001-first.md", "T-0005-fifth.md"]
    );
}

#[test]
fn a_status_change_rewrites_only_the_status_line() {
    let scratch = Scratch::new("ticket-status");
    let before = scratch.read("docs/tickets/T-0005-fifth.md");

    let output = scratch.soroe(&["ticket", "status", "T-0005", "in-progress"]);

    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        format!(
            "soroe ticket: T-0005 is now in-progress in {}\n",
            scratch.root.join("docs/tickets/T-0005-fifth.md").display()
        )
    );
    assert_eq!(
        scratch.read("docs/tickets/T-0005-fifth.md"),
        before.replace("status: todo\n", "status: in-progress\n")
    );
    assert_clean(&scratch);
    let board = scratch.soroe(&["board"]);
    assert!(
        stdout(&board).contains("In progress (1)\n  T-0005  Fifth\n"),
        "{}",
        stdout(&board)
    );
}

#[test]
fn abandoning_keeps_the_reason_and_passes_the_check() {
    let scratch = Scratch::new("ticket-abandon");

    let output = scratch.soroe(&[
        "ticket",
        "status",
        "T-0005",
        "abandoned",
        "--reason",
        "Superseded by T-0001.",
    ]);

    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(
        scratch
            .read("docs/tickets/T-0005-fifth.md")
            .ends_with("- Text.\n\n## Why abandoned\n\nSuperseded by T-0001.\n")
    );
    assert_clean(&scratch);
}

#[test]
fn abandoning_without_a_reason_is_refused() {
    let scratch = Scratch::new("ticket-no-reason");
    let before = scratch.read("docs/tickets/T-0005-fifth.md");

    let output = scratch.soroe(&["ticket", "status", "T-0005", "abandoned"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("a ticket is abandoned with its reason"),
        "{}",
        stdout(&output)
    );
    assert_eq!(scratch.read("docs/tickets/T-0005-fifth.md"), before);
}

#[test]
fn an_abandoned_ticket_is_not_reopened() {
    let scratch = Scratch::new("ticket-reopen");
    scratch.soroe(&["ticket", "status", "T-0005", "abandoned", "--reason", "No."]);
    let before = scratch.read("docs/tickets/T-0005-fifth.md");

    let output = scratch.soroe(&["ticket", "status", "T-0005", "todo"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("an abandoned ticket stays abandoned"),
        "{}",
        stdout(&output)
    );
    assert_eq!(scratch.read("docs/tickets/T-0005-fifth.md"), before);
}

#[test]
fn an_unknown_ticket_is_refused() {
    let scratch = Scratch::new("ticket-unknown");

    let output = scratch.soroe(&["ticket", "status", "T-0042", "done"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("there is no ticket T-0042"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn an_unknown_status_is_a_usage_error() {
    let scratch = Scratch::new("ticket-bad-status");

    let output = scratch.soroe(&["ticket", "status", "T-0005", "doing"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown status `doing`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_ticket_cannot_be_written_into_a_repository_that_cannot_be_read() {
    let missing = std::env::temp_dir().join(format!("soroe-cli-{}-nowhere", std::process::id()));

    let output = soroe(&[
        "ticket",
        "status",
        "T-0001",
        "done",
        "--root",
        missing.to_str().unwrap(),
    ]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn text_that_would_read_as_a_heading_is_refused_and_not_written() {
    for (name, arguments, message) in [
        (
            "heading-goal",
            &[
                "ticket",
                "new",
                "--title",
                "Refused",
                "--scope",
                "cross-cutting",
                "--goal",
                "## Done when",
                "--done-when",
                "Never.",
            ][..],
            "the goal `## Done when` starts with `#`",
        ),
        (
            "heading-condition",
            &[
                "ticket",
                "new",
                "--title",
                "Refused",
                "--scope",
                "cross-cutting",
                "--goal",
                "Nothing.",
                "--done-when",
                "# Never",
            ],
            "the condition `# Never` starts with `#`",
        ),
        (
            "heading-reason",
            &[
                "ticket",
                "status",
                "T-0005",
                "abandoned",
                "--reason",
                "## Notes",
            ],
            "the reason `## Notes` starts with `#`",
        ),
        (
            "fenced-goal",
            &[
                "ticket",
                "new",
                "--title",
                "Refused",
                "--scope",
                "cross-cutting",
                "--goal",
                "```rust",
                "--done-when",
                "Never.",
            ],
            "the goal ````rust` starts with a code fence",
        ),
        (
            "commented-reason",
            &[
                "ticket",
                "status",
                "T-0005",
                "abandoned",
                "--reason",
                "<!-- why",
            ],
            "the reason `<!-- why` holds `<!--`",
        ),
    ] {
        let scratch = Scratch::new(name);
        let before = scratch.read("docs/tickets/T-0005-fifth.md");

        let output = scratch.soroe(arguments);

        assert_eq!(output.status.code(), Some(1), "{name}: {}", stdout(&output));
        assert!(
            stdout(&output).contains(message),
            "{name}: {}",
            stdout(&output)
        );
        assert_eq!(
            scratch.ticket_files(),
            ["T-0001-first.md", "T-0005-fifth.md"],
            "{name}"
        );
        assert_eq!(
            scratch.read("docs/tickets/T-0005-fifth.md"),
            before,
            "{name}"
        );
    }
}

#[test]
fn a_title_with_a_long_first_word_gives_a_file_name_of_50_characters() {
    let scratch = Scratch::new("long-word");
    let word = "a".repeat(300);

    let output = scratch.soroe(&[
        "ticket",
        "new",
        "--title",
        &word,
        "--scope",
        "cross-cutting",
        "--goal",
        "Nothing.",
        "--done-when",
        "Never.",
    ]);

    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let name = format!("T-0006-{}.md", "a".repeat(50));
    assert_eq!(
        scratch.ticket_files(),
        [
            "T-0001-first.md".to_string(),
            "T-0005-fifth.md".to_string(),
            name
        ]
    );
    assert_clean(&scratch);
}

#[test]
fn abandoning_again_for_the_same_reason_writes_nothing_and_says_so() {
    let scratch = Scratch::new("abandon-twice");
    let abandon = [
        "ticket",
        "status",
        "T-0005",
        "abandoned",
        "--reason",
        "Superseded by T-0001.",
    ];
    scratch.soroe(&abandon);
    let before = scratch.read("docs/tickets/T-0005-fifth.md");

    let output = scratch.soroe(&abandon);

    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        "soroe ticket: T-0005 is already abandoned, nothing was written\n"
    );
    assert_eq!(scratch.read("docs/tickets/T-0005-fifth.md"), before);
}

#[test]
fn a_new_ticket_names_each_decision_and_earlier_ticket_once() {
    let scratch = Scratch::new("duplicate-ids");

    let output = scratch.new_ticket(&[
        "--decisions",
        "D-0001,D-0001",
        "--after",
        "T-0005",
        "--after",
        "T-0001,T-0005",
    ]);

    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let text = scratch.read("docs/tickets/T-0006-write-tickets-through-the-core.md");
    assert!(
        text.contains("decisions: [D-0001]\nafter: [T-0005, T-0001]\n---\n"),
        "{text}"
    );
    assert_clean(&scratch);
}

#[test]
fn every_path_of_this_repository_belongs_to_the_cross_cutting_scope() {
    let output = soroe(&[
        "context",
        "crates/soroe-core/src/lib.rs",
        "./docs//README.md",
        "a/file/that/does/not/exist.rs",
        "--root",
        &repository(),
    ]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    let blocks: Vec<&str> = text.split("\n\n").collect();
    assert_eq!(blocks.len(), 3, "{text}");
    for (block, path) in blocks.iter().zip([
        "crates/soroe-core/src/lib.rs",
        "docs/README.md",
        "a/file/that/does/not/exist.rs",
    ]) {
        assert!(
            block.starts_with(&format!("{path}\n  cross-cutting  Cross-cutting\n")),
            "{block}"
        );
        assert!(
            block.contains("    D-0011  accepted  Scopes carry authority\n"),
            "{block}"
        );
    }
}

fn scratch_with_two_scopes(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    scratch.write(
        "docs/scopes/cross-cutting.md",
        "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"src/**\", \"docs/**\"]\n---\n",
    );
    scratch.write(
        "docs/scopes/billing.md",
        "---\nid: billing\ntitle: Billing\nowners: [karim]\npaths: [\"src/billing/**\"]\ninherits: cross-cutting\n---\n",
    );
    for (file, id, title, status, scope) in [
        (
            "D-0002-amounts-in-cents.md",
            "D-0002",
            "Amounts in cents",
            "proposed",
            "billing",
        ),
        (
            "D-0003-floats-for-money.md",
            "D-0003",
            "Floats for money",
            "rejected",
            "billing",
        ),
    ] {
        scratch.write(
            &format!("docs/decisions/{file}"),
            &format!(
                "---\nid: {id}\ntitle: {title}\nstatus: {status}\nscope: {scope}\norigin: stated\ndate: 2026-12-21\n---\n\n## Decision\n\nText.\n\n## Why\n\nText.\n\n## Check\n\nText.\n"
            ),
        );
    }
    assert_clean(&scratch);
    scratch
}

#[test]
fn a_file_of_a_child_scope_gets_the_decisions_of_its_parent_too() {
    let scratch = scratch_with_two_scopes("context-inherited");
    let output = scratch.soroe(&["context", "src/billing/refund.rs", "Cargo.toml"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        "src/billing/refund.rs\n  billing  Billing\n    D-0002  proposed  Amounts in cents\n  cross-cutting  Cross-cutting\n    D-0001  accepted  One write path\n\nCargo.toml\n  belongs to no scope\n"
    );
}

#[test]
fn context_exits_with_1_and_prints_the_problems_when_the_knowledge_is_broken() {
    let scratch = scratch_with_two_scopes("context-broken");
    scratch.write(
        "docs/scopes/billing.md",
        "---\nid: billing\ntitle: Billing\nowners: [karim]\npaths: [\"src/billing/\"]\ninherits: cross-cutting\n---\n",
    );
    let output = scratch.soroe(&["context", "src/billing/refund.rs"]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stdout(&output).starts_with(
            "docs/scopes/billing.md:5: `src/billing/` is not a path pattern: it ends with `/`"
        ),
        "{}",
        stdout(&output)
    );
    assert!(stdout(&output).ends_with("soroe: 1 problem in 1 file\n"));
}

#[test]
fn context_exits_with_2_on_a_path_outside_the_repository() {
    let output = soroe(&["context", "../elsewhere.rs", "--root", &repository()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("`../elsewhere.rs` is not a path in the repository"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn context_exits_with_2_when_the_repository_cannot_be_read() {
    let missing =
        std::env::temp_dir().join(format!("soroe-cli-{}-context-missing", std::process::id()));
    let output = soroe(&["context", "a.rs", "--root", missing.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("which does not exist"));
}

#[test]
fn an_unknown_subcommand_shows_the_valid_ones_and_exits_with_2() {
    for (line, shown) in [
        (&["ticket", "close"][..], "<new|status>"),
        (&["hook", "bogus"], "<install|uninstall|claude-code|git>"),
        (&["hook", "install", "bogus"], "<claude-code|git>"),
        (&["hook", "uninstall", "bogus"], "<git>"),
        (
            &["deploy"],
            "<init|check|gates|board|context|intent|amendments|ticket|mcp|ui|hook>",
        ),
    ] {
        let output = soroe(line);
        assert_eq!(output.status.code(), Some(2), "{line:?}");
        assert!(output.stdout.is_empty(), "{line:?}");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(errors.contains(shown), "{line:?}: {errors}");
    }
}

#[test]
fn uninstalling_the_hook_of_claude_code_says_it_is_removed_by_hand_and_exits_with_2() {
    let output = soroe(&["hook", "uninstall", "claude-code"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(
        errors.contains("the hook of `claude-code` is removed from .claude/settings.json by hand"),
        "{errors}"
    );
    assert!(
        !stdout(&soroe(&["hook", "uninstall", "--help"])).contains("  claude-code  "),
        "the refusal is not listed as a command"
    );
}

#[test]
fn the_statuses_are_listed_in_the_help_and_in_the_error_of_a_missing_one() {
    let help = stdout(&soroe(&["ticket", "status", "--help"]));
    assert!(
        help.contains("todo, in-progress, needs-human, done or abandoned"),
        "{help}"
    );
    let output = soroe(&["ticket", "status", "T-0001"]);
    assert_eq!(output.status.code(), Some(2));
    let errors = String::from_utf8_lossy(&output.stderr);
    for status in ["todo", "in-progress", "needs-human", "done", "abandoned"] {
        assert!(errors.contains(status), "{status}: {errors}");
    }
}

#[test]
fn the_hook_entry_points_exit_with_0_on_help_and_a_leading_double_dash() {
    for arguments in [
        &["hook", "claude-code", "--help"][..],
        &["hook", "claude-code", "-h"],
        &["hook", "claude-code", "help"],
        &["hook", "claude-code", "--"],
        &["hook", "git", "--help"],
        &["hook", "git", "-h"],
        &["hook", "git", "--", "prepare-commit-msg", "file", "message"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{arguments:?}");
        assert!(output.stdout.is_empty(), "{arguments:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).starts_with("soroe hook"),
            "{arguments:?}"
        );
    }
}

#[test]
fn a_context_path_that_begins_with_one_dash_is_a_path() {
    let root = repository();
    for line in [
        vec!["context", "-x.rs", "--root", &root],
        vec!["context", "-5", "--root", &root],
        vec!["context", "a.rs", "-f", "--root", &root],
        vec!["context", "--root", &root, "-x.rs", "b.rs"],
        vec!["context", "a.rs", "--root", &root, "-f"],
        vec!["context", "--root", &root, "--", "-x.rs", "--root"],
    ] {
        let output = soroe(&line);
        assert_eq!(output.status.code(), Some(0), "{line:?}: {output:?}");
        let text = stdout(&output);
        for path in line
            .iter()
            .filter(|word| word.starts_with('-') && !word.starts_with("--") && word.len() > 1)
        {
            assert!(text.lines().any(|shown| shown == *path), "{path}: {text}");
        }
    }
    let after_a_double_dash = stdout(&soroe(&["context", "--root", &root, "--", "--root", "b"]));
    assert!(
        after_a_double_dash.lines().any(|line| line == "--root"),
        "{after_a_double_dash}"
    );
    assert!(
        after_a_double_dash.lines().any(|line| line == "b"),
        "{after_a_double_dash}"
    );
    for refused in [
        vec!["context", "a.rs", "--fast", "--root", &root],
        vec!["context", "-x.rs", "--root"],
    ] {
        let output = soroe(&refused);
        assert_eq!(output.status.code(), Some(2), "{refused:?}");
    }
    let help = soroe(&["context", "-x.rs", "-h"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains("Usage:"));
}
