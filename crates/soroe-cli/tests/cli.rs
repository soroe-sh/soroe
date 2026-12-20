#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::process::{Command, Output};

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
fn exits_with_2_on_a_usage_error() {
    let output = soroe(&["deploy"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown command `deploy`"));
}
