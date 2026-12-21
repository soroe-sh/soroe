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
    assert!(stdout(&output).contains("docs/decisions:1: this directory is missing"));
    assert!(stdout(&output).contains("3 problems in 3 files"));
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

const EVERY_COMMAND: [&[&str]; 5] = [&[], &["check"], &["gates"], &["board"], &["intent"]];

#[test]
fn every_command_answers_help_on_standard_output() {
    for command in EVERY_COMMAND.iter() {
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
    for command in EVERY_COMMAND.iter().skip(1) {
        let mut arguments = vec!["help"];
        arguments.extend(command.iter());
        let output = soroe(&arguments);
        assert_eq!(output.status.code(), Some(0), "{arguments:?}");
        assert!(stdout(&output).contains("Usage:"), "{arguments:?}");
        let mut long = command.to_vec();
        long.push("--help");
        assert_eq!(stdout(&output), stdout(&soroe(&long)), "{arguments:?}");
    }
}

#[test]
fn the_top_level_help_lists_each_command_and_explains_the_root_and_the_exit_codes() {
    let output = soroe(&["--help"]);
    let text = stdout(&output);
    for name in ["check", "gates", "board", "intent", "help"] {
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
}

const COMPLETE_DESCRIPTION: &str = "\
## Intent

Refuse a pull request with no record.

## Decisions applied

D-0021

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

#[test]
fn an_unknown_subcommand_shows_the_valid_ones_and_exits_with_2() {
    let output = soroe(&["deploy"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(errors.contains("<check|gates|board|intent>"), "{errors}");
}
