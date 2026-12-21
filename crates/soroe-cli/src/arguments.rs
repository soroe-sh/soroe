use std::path::PathBuf;

use soroe_core::application::Revisions;
use soroe_core::domain::{
    AtLeastOne, DecisionId, RepositoryPath, Revision, ScopeId, TextLine, TicketDraft, TicketId,
    TicketStatus,
};

pub const USAGE: &str = "\
soroe keeps a team's decisions aligned with what its agents do.

Usage:
  soroe check [--root <dir>]   Check the knowledge files under docs/
  soroe gates [--root <dir>]   List the gates and when each was last seen failing
  soroe board [--root <dir>]   List the tickets by status
  soroe context <path> [<path> ...] [--root <dir>]
                               List the scopes each path belongs to and the decisions
                               in force there. A path is relative to the repository
                               root and does not have to exist. After `--` every word
                               is a path
  soroe intent                 Check that a pull request description, read on standard
                               input, carries the intent record
  soroe amendments --base <revision> --main <revision> [--root <dir>]
                               Check that each decision of the main branch whose
                               `## Decision` section the working tree changes, from
                               the base revision and from the main branch, is dated
                               in its `amended` key, named under `## Decisions amended`
                               in the pull request description, read on standard
                               input, and that its gates are proven again; and that no
                               decision of the main branch is gone
  soroe ticket new --title <text> --scope <scope id> --goal <text>
                   --done-when <text> [--done-when <text> ...]
                   [--decisions <ids>] [--after <ids>] [--root <dir>]
                               Write a new ticket with the next free number. Each
                               `--done-when` is one condition. `<ids>` are separated
                               by commas, and the option can be repeated
  soroe ticket status <ticket id> <status> [--reason <text>] [--root <dir>]
                               Change the status of a ticket. `abandoned` needs a
                               `--reason`, which is kept under `## Why abandoned`
  soroe mcp [--root <dir>]     Serve the knowledge to agents over the Model Context
                               Protocol, on standard input and output, until standard
                               input ends. A harness starts it as a child process
  soroe ui [--root <dir>] [--port <number>]
                               Serve a read-only page that shows the knowledge, on
                               127.0.0.1 only, until it is stopped. It prints its
                               address. The port defaults to 7313, and 0 asks the
                               system for a free one
  soroe hook install claude-code [--root <dir>]
                               Add the hook of soroe to .claude/settings.json, the
                               project settings of Claude Code, and say what it wrote.
                               The hook runs `soroe` from the PATH
  soroe hook claude-code       What Claude Code runs: reads the input of a hook on
                               standard input and prints the decisions in force for
                               the edited file that this session was not given yet.
                               At the start of a session it names the session in
                               SOROE_SESSION for the git hook. It always exits with 0
  soroe hook install git [--root <dir>]
                               Install the git hook `prepare-commit-msg` that adds
                               `Soroe-Session: <SOROE_SESSION>` to the commit message
                               when SOROE_SESSION is set. A hook already there is kept
                               and runs first. Say what was written and moved
  soroe hook uninstall git [--root <dir>]
                               Remove that hook and put back the one it kept
  soroe hook git prepare-commit-msg <message file> [<source> [<object>]]
                               What the git hook runs. It always exits with 0
  soroe --version
  soroe --help

`--root` is the repository to read. It defaults to the current directory.

Exit codes: 0 when everything holds, 1 when a problem was found or a rule refused the
change, 2 when the command could not run: a usage error, such as a path outside the
repository, an unreadable or unwritable repository or unreadable standard input.
`amendments` exits with 2 when git cannot read a revision.
`context` exits with 0 when it could answer, also for a path that belongs to no scope.
`mcp` exits with 0 when standard input ends, and with 2 when it cannot write its answers.
`ui` runs until it is stopped, and exits with 2 when it cannot listen on its port.
`hook install claude-code` exits with 0 when the settings hold the hook, and with 2 when
it could not run on the settings file: a root that is not a directory, a file that
cannot be read or written, or one that soroe cannot rewrite without changing it. No rule
of soroe refuses anything there, so it never exits with 1.
`hook install git` and `hook uninstall git` exit with 0 when the hooks directory holds
what was asked, also when it held it already, and with 2 when they could not run: a root
that is not in a git repository, git missing from the PATH, a file that cannot be read
or written, or a name that soroe would need and that something else holds.
`hook claude-code` and `hook git` exit with 0 whatever happens, so that they never
block the agent or the commit.";

const CURRENT_DIRECTORY: &str = ".";
const NEW_TICKET_OPTIONS: [&str; 7] = [
    "--root",
    "--title",
    "--scope",
    "--goal",
    "--done-when",
    "--decisions",
    "--after",
];
const TICKET_STATUS_OPTIONS: [&str; 2] = ["--root", "--reason"];
const END_OF_OPTIONS: &str = "--";
const ID_SEPARATOR: char = ',';
const SPACE: char = ' ';
const CONTEXT_OPTIONS: [&str; 1] = ["--root"];
const AMENDMENTS_OPTIONS: [&str; 3] = ["--root", "--base", "--main"];
const UI_OPTIONS: [&str; 2] = ["--root", "--port"];
const HOOK_INSTALL_OPTIONS: [&str; 1] = ["--root"];
const HARNESS: &str = "claude-code";
const GIT: &str = "git";
const PREPARE_COMMIT_MESSAGE: &str = "prepare-commit-msg";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Check(PathBuf),
    Gates(PathBuf),
    Board(PathBuf),
    Mcp(PathBuf),
    Ui {
        root: PathBuf,
        port: u16,
    },
    Context {
        root: PathBuf,
        paths: AtLeastOne<RepositoryPath>,
    },
    Intent,
    Amendments {
        root: PathBuf,
        revisions: Revisions,
    },
    NewTicket {
        root: PathBuf,
        draft: TicketDraft,
    },
    TicketStatus {
        root: PathBuf,
        ticket: TicketId,
        status: TicketStatus,
        reason: Option<TextLine>,
    },
    InstallClaudeCodeHook(PathBuf),
    InstallGitHook(PathBuf),
    UninstallGitHook(PathBuf),
    GitHook(Vec<String>),
    ClaudeCodeHook {
        unexpected: Vec<String>,
    },
    Version,
    Help,
}

pub fn parse(words: &[String]) -> Result<Command, String> {
    let mut words = words.iter().map(String::as_str);
    let Some(name) = words.next() else {
        return Ok(Command::Help);
    };
    let command_on: fn(PathBuf) -> Command = match name {
        "intent" => {
            return words.next().map_or(Ok(Command::Intent), |other| {
                Err(format!("unexpected argument `{other}` after `{name}`"))
            });
        }
        "ticket" => return ticket(&mut words),
        "amendments" => return amendments(&mut words),
        "context" => return context(&mut words),
        "ui" => return ui(&mut words),
        "hook" => return hook(&mut words),
        "check" => Command::Check,
        "gates" => Command::Gates,
        "board" => Command::Board,
        "mcp" => Command::Mcp,
        "--version" | "-V" => return Ok(Command::Version),
        "--help" | "-h" | "help" => return Ok(Command::Help),
        other => return Err(format!("unknown command `{other}`")),
    };
    let mut root = PathBuf::from(CURRENT_DIRECTORY);
    while let Some(word) = words.next() {
        match word {
            "--root" => match words.next() {
                Some(directory) => root = PathBuf::from(directory),
                None => return Err("`--root` needs a directory".into()),
            },
            other => return Err(format!("unexpected argument `{other}` after `{name}`")),
        }
    }
    Ok(command_on(root))
}

fn amendments<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let mut root = None;
    let mut base = None;
    let mut main = None;
    while let Some(option) = words.next() {
        let value = value_of(option, words, &AMENDMENTS_OPTIONS, "amendments")?;
        match option {
            "--root" => once(&mut root, option, PathBuf::from(value))?,
            "--base" => once(&mut base, option, revision(option, value)?)?,
            "--main" => once(&mut main, option, revision(option, value)?)?,
            other => return Err(format!("unknown option `{other}` for `amendments`")),
        }
    }
    let needs = |option: &str| format!("`amendments` needs `{option}`");
    Ok(Command::Amendments {
        root: root.unwrap_or_else(|| PathBuf::from(CURRENT_DIRECTORY)),
        revisions: Revisions {
            base: base.ok_or_else(|| needs("--base"))?,
            main: main.ok_or_else(|| needs("--main"))?,
        },
    })
}

fn revision(option: &str, text: &str) -> Result<Revision, String> {
    Revision::parse(text).ok_or_else(|| {
        format!("`{option}` takes a revision that git can read, such as `origin/main` or a commit id, in one word; `{text}` is not one")
    })
}

fn ui<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let mut root = None;
    let mut port = None;
    while let Some(option) = words.next() {
        let value = value_of(option, words, &UI_OPTIONS, "ui")?;
        match option {
            "--root" => once(&mut root, option, PathBuf::from(value))?,
            "--port" => once(&mut port, option, port_number(value)?)?,
            other => return Err(format!("unknown option `{other}` for `ui`")),
        }
    }
    Ok(Command::Ui {
        root: root.unwrap_or_else(|| PathBuf::from(CURRENT_DIRECTORY)),
        port: port.unwrap_or(soroe_ui::DEFAULT_PORT),
    })
}

fn hook<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    match words.next() {
        Some(HARNESS) => Ok(Command::ClaudeCodeHook {
            unexpected: words.map(str::to_string).collect(),
        }),
        Some(GIT) => Ok(Command::GitHook(words.map(str::to_string).collect())),
        Some(action @ ("install" | "uninstall")) => {
            let target = words.next();
            let mut root = None;
            while let Some(option) = words.next() {
                let value = value_of(
                    option,
                    words,
                    &HOOK_INSTALL_OPTIONS,
                    &format!("hook {action}"),
                )?;
                once(&mut root, option, PathBuf::from(value))?;
            }
            let root = root.unwrap_or_else(|| PathBuf::from(CURRENT_DIRECTORY));
            match (action, target) {
                ("install", Some(HARNESS)) => Ok(Command::InstallClaudeCodeHook(root)),
                ("install", Some(GIT)) => Ok(Command::InstallGitHook(root)),
                ("uninstall", Some(GIT)) => Ok(Command::UninstallGitHook(root)),
                ("install", Some(other)) => Err(format!(
                    "soroe has no hook for `{other}`: use `{HARNESS}` or `{GIT}`"
                )),
                (_, Some(other)) => Err(format!(
                    "soroe cannot uninstall a hook for `{other}`: only `{GIT}`, and the hook of `{HARNESS}` is removed from .claude/settings.json by hand"
                )),
                ("install", None) => Err(format!("`hook install` needs `{HARNESS}` or `{GIT}`")),
                (_, None) => Err(format!("`hook uninstall` needs `{GIT}`")),
            }
        }
        Some(other) => Err(format!(
            "unknown command `hook {other}`: use `hook install {HARNESS}`, `hook install {GIT}`, `hook uninstall {GIT}`, `hook {HARNESS}` or `hook {GIT} prepare-commit-msg`"
        )),
        None => Err(format!(
            "`hook` needs `install`, `uninstall`, `{HARNESS}` or `{GIT}`"
        )),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct PrepareCommitMessage {
    pub message_file: PathBuf,
    pub source: Option<String>,
    pub unexpected: Vec<String>,
}

pub fn git_hook_call(words: &[String]) -> Result<PrepareCommitMessage, String> {
    let mut words = words.iter();
    match words.next().map(String::as_str) {
        Some(PREPARE_COMMIT_MESSAGE) => {}
        Some(other) => {
            return Err(format!(
                "soroe does nothing on the git hook `{other}`, only on `{PREPARE_COMMIT_MESSAGE}`"
            ));
        }
        None => {
            return Err(format!(
                "no git hook was named: use `{PREPARE_COMMIT_MESSAGE}`"
            ));
        }
    }
    let message_file = words
        .next()
        .map(PathBuf::from)
        .ok_or_else(|| "git named no file for the commit message".to_string())?;
    let source = words.next().cloned();
    let _object = words.next();
    Ok(PrepareCommitMessage {
        message_file,
        source,
        unexpected: words.cloned().collect(),
    })
}

fn port_number(text: &str) -> Result<u16, String> {
    let is_digits = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    is_digits
        .then(|| text.parse::<u16>().ok())
        .flatten()
        .ok_or_else(|| {
            format!("`{text}` is not a port: write a number from 0 to 65535, where 0 asks the system for a free one")
        })
}

fn context<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let mut root = None;
    let mut paths = Vec::new();
    while let Some(word) = words.next() {
        if word == END_OF_OPTIONS {
            for path in words.by_ref() {
                paths.push(repository_path(path)?);
            }
        } else if word.starts_with("--") {
            let value = value_of(word, words, &CONTEXT_OPTIONS, "context")?;
            once(&mut root, word, PathBuf::from(value))?;
        } else {
            paths.push(repository_path(word)?);
        }
    }
    Ok(Command::Context {
        root: root.unwrap_or_else(|| PathBuf::from(CURRENT_DIRECTORY)),
        paths: AtLeastOne::from_vec(paths)
            .ok_or_else(|| "`context` needs at least one path".to_string())?,
    })
}

fn ticket<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    match words.next() {
        Some("new") => new_ticket(words),
        Some("status") => ticket_status(words),
        Some(other) => Err(format!(
            "unknown command `ticket {other}`: use `ticket new` or `ticket status`"
        )),
        None => Err("`ticket` needs `new` or `status`".into()),
    }
}

#[derive(Default)]
struct NewTicketOptions {
    root: Option<PathBuf>,
    title: Option<TextLine>,
    scope: Option<ScopeId>,
    goal: Option<TextLine>,
    done_when: Vec<TextLine>,
    decisions: Vec<DecisionId>,
    after: Vec<TicketId>,
}

fn new_ticket<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let mut options = NewTicketOptions::default();
    while let Some(option) = words.next() {
        let value = value_of(option, words, &NEW_TICKET_OPTIONS, "ticket new")?;
        match option {
            "--root" => once(&mut options.root, option, PathBuf::from(value))?,
            "--title" => once(&mut options.title, option, text_line(option, value)?)?,
            "--scope" => once(&mut options.scope, option, scope_id(value)?)?,
            "--goal" => once(&mut options.goal, option, text_line(option, value)?)?,
            "--done-when" => options.done_when.push(text_line(option, value)?),
            "--decisions" => options.decisions.extend(ids(value, decision_id)?),
            "--after" => options.after.extend(ids(value, ticket_id)?),
            other => return Err(format!("unknown option `{other}` for `ticket new`")),
        }
    }
    let draft = TicketDraft {
        title: options.title.ok_or_else(|| needs("--title"))?,
        scope: options.scope.ok_or_else(|| needs("--scope"))?,
        goal: options.goal.ok_or_else(|| needs("--goal"))?,
        done_when: AtLeastOne::from_vec(options.done_when).ok_or_else(|| needs("--done-when"))?,
        decisions: options.decisions,
        after: options.after,
    };
    Ok(Command::NewTicket {
        root: options
            .root
            .unwrap_or_else(|| PathBuf::from(CURRENT_DIRECTORY)),
        draft,
    })
}

fn ticket_status<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Command, String> {
    let ticket = words
        .next()
        .ok_or_else(|| "`ticket status` needs a ticket id and a status".to_string())
        .and_then(ticket_id)?;
    let status = words.next().ok_or_else(|| {
        format!(
            "`ticket status` needs a status: use {}",
            TicketStatus::CHOICES
        )
    })?;
    let status = TicketStatus::try_from(status).map_err(|refusal| refusal.to_string())?;
    let mut root = None;
    let mut reason = None;
    while let Some(option) = words.next() {
        let value = value_of(option, words, &TICKET_STATUS_OPTIONS, "ticket status")?;
        match option {
            "--root" => once(&mut root, option, PathBuf::from(value))?,
            "--reason" => once(&mut reason, option, text_line(option, value)?)?,
            other => return Err(format!("unknown option `{other}` for `ticket status`")),
        }
    }
    Ok(Command::TicketStatus {
        root: root.unwrap_or_else(|| PathBuf::from(CURRENT_DIRECTORY)),
        ticket,
        status,
        reason,
    })
}

fn value_of<'a>(
    option: &str,
    words: &mut impl Iterator<Item = &'a str>,
    options: &[&str],
    command: &str,
) -> Result<&'a str, String> {
    if !options.contains(&option) {
        return Err(format!("unknown option `{option}` for `{command}`"));
    }
    match words.next() {
        Some(value) if !options.contains(&value) => Ok(value),
        _ => Err(format!("`{option}` needs a value")),
    }
}

fn once<T>(slot: &mut Option<T>, option: &str, value: T) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("`{option}` is given twice"));
    }
    *slot = Some(value);
    Ok(())
}

fn needs(option: &str) -> String {
    format!("`ticket new` needs `{option}`")
}

fn text_line(option: &str, text: &str) -> Result<TextLine, String> {
    TextLine::try_from(text).map_err(|refusal| format!("`{option}` {refusal}"))
}

fn scope_id(text: &str) -> Result<ScopeId, String> {
    ScopeId::try_from(text).map_err(|refusal| refusal.to_string())
}

fn decision_id(text: &str) -> Result<DecisionId, String> {
    DecisionId::try_from(text).map_err(|refusal| refusal.to_string())
}

fn ticket_id(text: &str) -> Result<TicketId, String> {
    TicketId::try_from(text).map_err(|refusal| refusal.to_string())
}

fn repository_path(text: &str) -> Result<RepositoryPath, String> {
    RepositoryPath::parse(text)
        .map_err(|refusal| format!("`{text}` is not a path in the repository: {refusal}"))
}

fn ids<T>(text: &str, parse: fn(&str) -> Result<T, String>) -> Result<Vec<T>, String> {
    let pieces: Vec<&str> = text.split(ID_SEPARATOR).collect();
    let last = pieces.len().saturating_sub(1);
    pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| {
            let after_a_comma = if index > 0 {
                piece.trim_start_matches(SPACE)
            } else {
                piece
            };
            let before_a_comma = if index < last {
                after_a_comma.trim_end_matches(SPACE)
            } else {
                after_a_comma
            };
            parse(before_a_comma)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse(&words(&[])), Ok(Command::Help));
        assert_eq!(parse(&words(&["--version"])), Ok(Command::Version));
        assert_eq!(
            parse(&words(&["check"])),
            Ok(Command::Check(PathBuf::from(".")))
        );
        assert_eq!(
            parse(&words(&["gates", "--root", "/repo"])),
            Ok(Command::Gates(PathBuf::from("/repo")))
        );
        assert_eq!(
            parse(&words(&["board"])),
            Ok(Command::Board(PathBuf::from(".")))
        );
        assert_eq!(parse(&words(&["intent"])), Ok(Command::Intent));
        assert_eq!(
            parse(&words(&["mcp", "--root", "/repo"])),
            Ok(Command::Mcp(PathBuf::from("/repo")))
        );
        assert_eq!(
            parse(&words(&["mcp", "--stdio"])),
            Err("unexpected argument `--stdio` after `mcp`".to_string())
        );
    }

    #[test]
    fn parses_the_amendments_command() {
        assert_eq!(
            parse(&words(&[
                "amendments",
                "--main",
                "origin/main",
                "--base",
                "abc123"
            ])),
            Ok(Command::Amendments {
                root: PathBuf::from("."),
                revisions: Revisions {
                    base: Revision::parse("abc123").unwrap(),
                    main: Revision::parse("origin/main").unwrap(),
                },
            })
        );
        assert_eq!(
            parse(&words(&["amendments", "--base", "abc123"])),
            Err("`amendments` needs `--main`".to_string())
        );
        assert_eq!(
            parse(&words(&["amendments", "--main", "main", "--base", "main branch"])),
            Err("`--base` takes a revision that git can read, such as `origin/main` or a commit id, in one word; `main branch` is not one".to_string())
        );
        assert_eq!(
            parse(&words(&["amendments", "--main", "main", "--main", "main"])),
            Err("`--main` is given twice".to_string())
        );
    }

    #[test]
    fn parses_the_hook_commands() {
        assert_eq!(
            parse(&words(&["hook", "install", "claude-code"])),
            Ok(Command::InstallClaudeCodeHook(PathBuf::from(".")))
        );
        assert_eq!(
            parse(&words(&[
                "hook",
                "install",
                "claude-code",
                "--root",
                "/repo"
            ])),
            Ok(Command::InstallClaudeCodeHook(PathBuf::from("/repo")))
        );
        assert_eq!(
            parse(&words(&["hook", "install", "git", "--root", "/repo"])),
            Ok(Command::InstallGitHook(PathBuf::from("/repo")))
        );
        assert_eq!(
            parse(&words(&["hook", "uninstall", "git"])),
            Ok(Command::UninstallGitHook(PathBuf::from(".")))
        );
        assert_eq!(
            parse(&words(&["hook", "claude-code"])),
            Ok(Command::ClaudeCodeHook {
                unexpected: Vec::new()
            })
        );
        assert_eq!(
            parse(&words(&["hook", "claude-code", "--later"])),
            Ok(Command::ClaudeCodeHook {
                unexpected: words(&["--later"])
            })
        );
        assert_eq!(
            parse(&words(&["hook", "git"])),
            Ok(Command::GitHook(Vec::new()))
        );
        assert_eq!(
            parse(&words(&["hook", "install", "codex"])),
            Err("soroe has no hook for `codex`: use `claude-code` or `git`".to_string())
        );
        assert!(
            parse(&words(&["hook", "uninstall", "claude-code"]))
                .unwrap_err()
                .contains("removed from .claude/settings.json by hand")
        );
        assert_eq!(
            parse(&words(&["hook", "install", "claude-code", "--port", "1"])),
            Err("unknown option `--port` for `hook install`".to_string())
        );
        assert_eq!(
            parse(&words(&["hook"])),
            Err("`hook` needs `install`, `uninstall`, `claude-code` or `git`".to_string())
        );
    }

    #[test]
    fn reads_what_git_hands_to_its_hook() {
        assert_eq!(
            git_hook_call(&words(&["prepare-commit-msg", ".git/COMMIT_EDITMSG"])),
            Ok(PrepareCommitMessage {
                message_file: PathBuf::from(".git/COMMIT_EDITMSG"),
                source: None,
                unexpected: Vec::new()
            })
        );
        assert_eq!(
            git_hook_call(&words(&[
                "prepare-commit-msg",
                ".git/COMMIT_EDITMSG",
                "commit",
                "HEAD",
                "extra"
            ])),
            Ok(PrepareCommitMessage {
                message_file: PathBuf::from(".git/COMMIT_EDITMSG"),
                source: Some("commit".to_string()),
                unexpected: words(&["extra"])
            })
        );
        assert!(git_hook_call(&words(&["prepare-commit-msg"])).is_err());
        assert!(git_hook_call(&words(&["commit-msg", "x"])).is_err());
        assert!(git_hook_call(&[]).is_err());
    }

    #[test]
    fn parses_the_page_command() {
        assert_eq!(
            parse(&words(&["ui"])),
            Ok(Command::Ui {
                root: PathBuf::from("."),
                port: 7313
            })
        );
        assert_eq!(
            parse(&words(&["ui", "--port", "0", "--root", "/repo"])),
            Ok(Command::Ui {
                root: PathBuf::from("/repo"),
                port: 0
            })
        );
        for port in ["65536", "-1", "+80", "http", ""] {
            assert_eq!(
                parse(&words(&["ui", "--port", port])),
                Err(format!(
                    "`{port}` is not a port: write a number from 0 to 65535, where 0 asks the system for a free one"
                )),
                "{port}"
            );
        }
        assert_eq!(
            parse(&words(&["ui", "--host", "0.0.0.0"])),
            Err("unknown option `--host` for `ui`".to_string())
        );
        assert_eq!(
            parse(&words(&["ui", "--port", "1", "--port", "2"])),
            Err("`--port` is given twice".to_string())
        );
    }

    #[test]
    fn parses_a_new_ticket() {
        let command = parse(&words(&[
            "ticket",
            "new",
            "--title",
            "Write tickets",
            "--scope",
            "cross-cutting",
            "--goal",
            "Let soroe write them.",
            "--done-when",
            "One.",
            "--done-when",
            "Two.",
            "--decisions",
            "D-0009, D-0029",
            "--after",
            "T-0008",
            "--after",
            "T-0007",
            "--root",
            "/repo",
        ]));
        let Ok(Command::NewTicket { root, draft }) = command else {
            panic!("{command:?}");
        };
        assert_eq!(root, PathBuf::from("/repo"));
        assert_eq!(draft.title.as_str(), "Write tickets");
        assert_eq!(draft.done_when.as_slice().len(), 2);
        assert_eq!(draft.decisions.len(), 2);
        let after: Vec<&str> = draft.after.iter().map(|id| id.as_str()).collect();
        assert_eq!(after, ["T-0008", "T-0007"]);
    }

    #[test]
    fn ids_are_split_on_commas_and_only_the_spaces_around_a_comma_are_dropped() {
        let decisions = |value: &str| {
            parse(&words(&[
                "ticket",
                "new",
                "--title",
                "T",
                "--scope",
                "s",
                "--goal",
                "G",
                "--done-when",
                "D",
                "--decisions",
                value,
            ]))
            .map(|command| match command {
                Command::NewTicket { draft, .. } => draft
                    .decisions
                    .iter()
                    .map(|id| id.as_str().to_string())
                    .collect::<Vec<String>>(),
                _ => Vec::new(),
            })
        };
        for value in ["D-0009,D-0029", "D-0009, D-0029", "D-0009  ,  D-0029"] {
            assert_eq!(
                decisions(value),
                Ok(vec!["D-0009".to_string(), "D-0029".to_string()]),
                "{value:?}"
            );
        }
        for (value, refused) in [
            (" D-0009", " D-0009"),
            ("D-0009 ", "D-0009 "),
            ("D-0009, D-0029 ", "D-0029 "),
            ("D-0009,\tD-0029", "\tD-0029"),
            ("D-0009,,D-0029", ""),
            ("", ""),
        ] {
            assert_eq!(
                decisions(value),
                Err(format!("`{refused}` is not a decision id: write `D-0000`")),
                "{value:?}"
            );
        }
        assert_eq!(
            parse(&words(&[
                "ticket",
                "new",
                "--title",
                "T",
                "--scope",
                "s",
                "--goal",
                "G",
                "--done-when",
                "D",
                "--after",
                " T-0001",
            ])),
            Err("` T-0001` is not a ticket id: write `T-0000`".to_string())
        );
        assert_eq!(
            parse(&words(&[
                "ticket",
                "new",
                "--title",
                "T",
                "--scope",
                " cross-cutting",
                "--goal",
                "G",
                "--done-when",
                "D",
            ])),
            Err(
                "` cross-cutting` is not a scope id: use lowercase letters, digits and hyphens"
                    .to_string()
            )
        );
    }

    #[test]
    fn parses_a_status_change() {
        assert_eq!(
            parse(&words(&[
                "ticket",
                "status",
                "T-0009",
                "abandoned",
                "--reason",
                "Superseded."
            ])),
            Ok(Command::TicketStatus {
                root: PathBuf::from("."),
                ticket: TicketId::parse("T-0009").unwrap(),
                status: TicketStatus::Abandoned,
                reason: TextLine::parse("Superseded."),
            })
        );
    }

    #[test]
    fn refuses_a_ticket_command_that_is_incomplete_or_malformed() {
        let complete = [
            "ticket",
            "new",
            "--title",
            "T",
            "--scope",
            "s",
            "--goal",
            "G",
            "--done-when",
            "D",
        ];
        assert!(parse(&words(&complete)).is_ok());
        for wrong in [
            &["ticket"][..],
            &["ticket", "close"],
            &[
                "ticket", "new", "--title", "T", "--scope", "s", "--goal", "G",
            ],
            &[
                "ticket",
                "new",
                "--title",
                "T",
                "--title",
                "U",
                "--scope",
                "s",
                "--goal",
                "G",
                "--done-when",
                "D",
            ],
            &[
                "ticket",
                "new",
                "--title",
                " ",
                "--scope",
                "s",
                "--goal",
                "G",
                "--done-when",
                "D",
            ],
            &[
                "ticket",
                "new",
                "--title",
                "T",
                "--scope",
                "Billing",
                "--goal",
                "G",
                "--done-when",
                "D",
            ],
            &[
                "ticket",
                "new",
                "--title",
                "T",
                "--scope",
                "s",
                "--goal",
                "G",
                "--done-when",
                "D",
                "--decisions",
                "D-1",
            ],
            &[
                "ticket",
                "new",
                "--title",
                "T",
                "--scope",
                "s",
                "--goal",
                "G",
                "--done-when",
                "D",
                "--after",
            ],
            &["ticket", "status"],
            &["ticket", "status", "T-0009"],
            &["ticket", "status", "T-9", "done"],
            &["ticket", "status", "T-0009", "doing"],
            &["ticket", "status", "T-0009", "done", "--fast", "x"],
            &["ticket", "status", "T-0009", "abandoned", "--reason"],
        ] {
            assert!(parse(&words(wrong)).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn an_unknown_ticket_option_is_named_as_unknown() {
        assert_eq!(
            parse(&words(&["ticket", "new", "--foo"])),
            Err("unknown option `--foo` for `ticket new`".to_string())
        );
        assert_eq!(
            parse(&words(&["ticket", "new", "--foo", "bar"])),
            Err("unknown option `--foo` for `ticket new`".to_string())
        );
        assert_eq!(
            parse(&words(&["ticket", "status", "T-0009", "done", "--fast"])),
            Err("unknown option `--fast` for `ticket status`".to_string())
        );
    }

    #[test]
    fn an_option_name_is_not_taken_as_the_value_of_another() {
        assert_eq!(
            parse(&words(&[
                "ticket",
                "new",
                "--title",
                "--scope",
                "cross-cutting",
                "--goal",
                "G",
                "--done-when",
                "D",
            ])),
            Err("`--title` needs a value".to_string())
        );
        assert_eq!(
            parse(&words(&["ticket", "new", "--goal"])),
            Err("`--goal` needs a value".to_string())
        );
        assert_eq!(
            parse(&words(&[
                "ticket",
                "status",
                "T-0009",
                "abandoned",
                "--reason",
                "--root",
                "/repo",
            ])),
            Err("`--reason` needs a value".to_string())
        );
    }

    #[test]
    fn parses_the_paths_to_give_a_context_for() {
        let Ok(Command::Context { root, paths }) = parse(&words(&[
            "context",
            "./src//lib.rs",
            "--root",
            "/repo",
            "docs",
        ])) else {
            panic!("not a context command");
        };
        assert_eq!(root, PathBuf::from("/repo"));
        let paths: Vec<&str> = paths.as_slice().iter().map(|path| path.as_str()).collect();
        assert_eq!(paths, ["src/lib.rs", "docs"]);
    }

    #[test]
    fn refuses_a_context_command_without_a_readable_path() {
        assert_eq!(
            parse(&words(&["context"])),
            Err("`context` needs at least one path".to_string())
        );
        assert_eq!(
            parse(&words(&["context", "../outside.rs"])),
            Err(
                "`../outside.rs` is not a path in the repository: it leaves the repository through `..`"
                    .to_string()
            )
        );
        for wrong in [
            &["context", "a.rs", "--root"][..],
            &["context", "a.rs", "--fast", "x"],
            &["context", "a.rs", "--root", "/a", "--root", "/b"],
            &["context", "/etc/passwd"],
        ] {
            assert!(parse(&words(wrong)).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_double_dash_ends_the_options_of_a_context_command() {
        let Ok(Command::Context { root, paths }) = parse(&words(&[
            "context", "--root", "/repo", "--", "--odd.rs", "--root", "b",
        ])) else {
            panic!("not a context command");
        };
        assert_eq!(root, PathBuf::from("/repo"));
        let paths: Vec<&str> = paths.as_slice().iter().map(|path| path.as_str()).collect();
        assert_eq!(paths, ["--odd.rs", "--root", "b"]);
        assert_eq!(
            parse(&words(&["context", "--"])),
            Err("`context` needs at least one path".to_string())
        );
        assert!(parse(&words(&["context", "--", "../out"])).is_err());
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for unknown in [
            &["deploy"][..],
            &["check", "--root"],
            &["check", "--fast"],
            &["check", "extra"],
            &["intent", "--root", "/repo"],
            &["intent", "extra"],
        ] {
            assert!(parse(&words(unknown)).is_err(), "{unknown:?}");
        }
    }
}
