//! `soroe`, the command line of soroe.

use std::env;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use soroe_core::knowledge::{self, Report};

const USAGE: &str = "\
soroe keeps a team's decisions aligned with what its agents do.

Usage:
  soroe check [--root <dir>]   Check the knowledge files under docs/
  soroe gates [--root <dir>]   List the gates and when each was last seen failing
  soroe --version
  soroe --help

`--root` is the repository to read. It defaults to the current directory.

Exit codes: 0 when everything holds, 1 when a problem was found, 2 on a usage error.";

/// What the command line asked for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Check(PathBuf),
    Gates(PathBuf),
    Version,
    Help,
}

/// What a command prints, and the code it exits with.
struct Outcome {
    text: String,
    ok: bool,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let command = match parse(&arguments) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("soroe: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&command) {
        Ok(outcome) => {
            print!("{}", outcome.text);
            if outcome.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("soroe: cannot read the repository: {error}");
            ExitCode::from(1)
        }
    }
}

fn parse(arguments: &[String]) -> Result<Command, String> {
    let mut arguments = arguments.iter().map(String::as_str);
    let Some(name) = arguments.next() else {
        return Ok(Command::Help);
    };
    let command: fn(PathBuf) -> Command = match name {
        "check" => Command::Check,
        "gates" => Command::Gates,
        "--version" | "-V" => return Ok(Command::Version),
        "--help" | "-h" | "help" => return Ok(Command::Help),
        other => return Err(format!("unknown command `{other}`")),
    };
    let mut root = PathBuf::from(".");
    while let Some(argument) = arguments.next() {
        match argument {
            "--root" => match arguments.next() {
                Some(dir) => root = PathBuf::from(dir),
                None => return Err("`--root` needs a directory".into()),
            },
            other => return Err(format!("unexpected argument `{other}` after `{name}`")),
        }
    }
    Ok(command(root))
}

fn run(command: &Command) -> io::Result<Outcome> {
    Ok(match command {
        Command::Check(root) => check(&knowledge::check(root)?),
        Command::Gates(root) => gates(&knowledge::check(root)?),
        Command::Version => Outcome {
            text: format!("soroe {}\n", soroe_core::VERSION),
            ok: true,
        },
        Command::Help => Outcome {
            text: format!("{USAGE}\n"),
            ok: true,
        },
    })
}

fn check(report: &Report) -> Outcome {
    if let Some(outcome) = problems(report) {
        return outcome;
    }
    let mut text = format!(
        "soroe check: {}, {}, {}: no problem\n",
        count(report.decisions.len(), "decision"),
        count(report.scopes.len(), "scope"),
        count(report.gates.len(), "gate"),
    );
    let unenforced = report.decisions_without_gate();
    let ids: Vec<&str> = unenforced.iter().map(|d| d.id.as_str()).collect();
    let _ = writeln!(
        text,
        "  decisions in force with no gate: {}{}",
        ids.len(),
        listed(&ids)
    );
    let unproven = report.gates_never_proven();
    let ids: Vec<&str> = unproven.iter().map(|g| g.id.as_str()).collect();
    let _ = writeln!(text, "  gates never proven: {}{}", ids.len(), listed(&ids));
    Outcome { text, ok: true }
}

fn gates(report: &Report) -> Outcome {
    if let Some(outcome) = problems(report) {
        return outcome;
    }
    let rows: Vec<[String; 3]> = report
        .gates
        .iter()
        .map(|gate| {
            [
                gate.id.clone(),
                gate.enforces.join(", "),
                gate.proven.to_string(),
            ]
        })
        .collect();
    let header = ["gate", "enforces", "last seen failing"].map(String::from);
    let mut text = table(&header, &rows);
    let unproven = report.gates_never_proven().len();
    let _ = match unproven {
        0 => writeln!(
            text,
            "\nEvery gate has failed at least once on a known violation."
        ),
        _ => writeln!(
            text,
            "\n{} never failed: nothing shows that {} anything.",
            count(unproven, "gate"),
            if unproven == 1 {
                "it checks"
            } else {
                "they check"
            },
        ),
    };
    Outcome { text, ok: true }
}

/// The findings, when there are any. No summary is printed over broken files.
fn problems(report: &Report) -> Option<Outcome> {
    if report.is_clean() {
        return None;
    }
    let mut text = String::new();
    for finding in &report.findings {
        let _ = writeln!(text, "{finding}");
    }
    let files: std::collections::BTreeSet<&Path> = report
        .findings
        .iter()
        .map(|finding| finding.path.as_path())
        .collect();
    let _ = writeln!(
        text,
        "\nsoroe: {} in {}",
        count(report.findings.len(), "problem"),
        count(files.len(), "file"),
    );
    Some(Outcome { text, ok: false })
}

fn count(n: usize, noun: &str) -> String {
    match n {
        1 => format!("1 {noun}"),
        _ => format!("{n} {noun}s"),
    }
}

fn listed(ids: &[&str]) -> String {
    match ids {
        [] => String::new(),
        _ => format!(" ({})", ids.join(", ")),
    }
}

/// A plain text table: columns padded to their widest cell, two spaces apart.
fn table(header: &[String; 3], rows: &[[String; 3]]) -> String {
    let mut widths = header.each_ref().map(|cell| cell.chars().count());
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let mut text = String::new();
    for row in std::iter::once(header).chain(rows) {
        let cells: Vec<String> = row
            .iter()
            .zip(widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect();
        let _ = writeln!(text, "{}", cells.join("  ").trim_end());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse(&arguments(&[])), Ok(Command::Help));
        assert_eq!(parse(&arguments(&["--version"])), Ok(Command::Version));
        assert_eq!(
            parse(&arguments(&["check"])),
            Ok(Command::Check(PathBuf::from(".")))
        );
        assert_eq!(
            parse(&arguments(&["gates", "--root", "/repo"])),
            Ok(Command::Gates(PathBuf::from("/repo")))
        );
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for words in [
            &["deploy"][..],
            &["check", "--root"],
            &["check", "--fast"],
            &["check", "extra"],
        ] {
            assert!(parse(&arguments(words)).is_err(), "{words:?}");
        }
    }

    #[test]
    fn pads_a_table_to_its_widest_cells() {
        let header = ["gate", "enforces", "last seen failing"].map(String::from);
        let rows = [["rust-fmt", "D-0019", "never"].map(String::from)];
        assert_eq!(
            table(&header, &rows),
            "gate      enforces  last seen failing\nrust-fmt  D-0019    never\n"
        );
    }
}
