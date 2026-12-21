use std::any::Any;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{ArgMatches, Error};
use soroe_core::application::Revisions;
use soroe_core::domain::{
    AtLeastOne, DecisionId, Revision, ScopeId, TextLine, TicketDraft, TicketId, TicketStatus,
};

use crate::grammar::{self, *};

const PREPARE_COMMIT_MESSAGE: &str = "prepare-commit-msg";
const HELP_FLAG: &str = "--help";
const EXIT_COULD_NOT_RUN: u8 = 2;
const EXIT_NOTHING_TO_REFUSE: u8 = 0;

pub type NamedRoot = Option<PathBuf>;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Check(NamedRoot),
    Gates(NamedRoot),
    Board(NamedRoot),
    Mcp(NamedRoot),
    Ui {
        root: NamedRoot,
        port: u16,
    },
    Context {
        root: NamedRoot,
        paths: AtLeastOne<String>,
    },
    Intent,
    Amendments {
        root: NamedRoot,
        revisions: Revisions,
    },
    NewTicket {
        root: NamedRoot,
        draft: TicketDraft,
    },
    TicketStatus {
        root: NamedRoot,
        ticket: TicketId,
        status: TicketStatus,
        reason: Option<TextLine>,
    },
    InstallClaudeCodeHook(NamedRoot),
    InstallGitHook(NamedRoot),
    UninstallGitHook(NamedRoot),
    GitHook(Vec<String>),
    ClaudeCodeHook {
        unexpected: Vec<String>,
    },
}

#[derive(Debug)]
pub struct Printed(Error);

impl Printed {
    pub fn print(&self) {
        let _ = self.0.print();
    }

    pub fn exit_code(&self) -> u8 {
        if self.0.use_stderr() {
            EXIT_COULD_NOT_RUN
        } else {
            EXIT_NOTHING_TO_REFUSE
        }
    }
}

#[derive(Debug)]
pub enum Parsed {
    Run(Command),
    Print(Printed),
}

pub fn parse(words: &[String]) -> Parsed {
    let outcome = if words.is_empty() {
        Err(help_of_the_whole())
    } else {
        parse_command(words)
    };
    match outcome {
        Ok(command) => Parsed::Run(command),
        Err(error) if error.use_stderr() => match a_hook_that_must_not_fail(words) {
            Some(command) => Parsed::Run(command),
            None => Parsed::Print(Printed(error)),
        },
        Err(error) => Parsed::Print(Printed(error)),
    }
}

fn help_of_the_whole() -> Error {
    match grammar::command().try_get_matches_from([NAME, HELP_FLAG]) {
        Err(help) => help,
        Ok(_) => Error::raw(ErrorKind::DisplayHelp, "soroe has no help to show"),
    }
}

fn a_hook_that_must_not_fail(words: &[String]) -> Option<Command> {
    let rest = |count: usize| words.iter().skip(count).cloned().collect();
    match words {
        [hook, name, ..] if hook == HOOK && name == CLAUDE_CODE => Some(Command::ClaudeCodeHook {
            unexpected: rest(2),
        }),
        [hook, name, ..] if hook == HOOK && name == GIT => Some(Command::GitHook(rest(2))),
        _ => None,
    }
}

fn parse_command(words: &[String]) -> Result<Command, Error> {
    let arguments = std::iter::once(NAME.to_string()).chain(words.iter().cloned());
    let matches = grammar::command().try_get_matches_from(arguments)?;
    match matches.subcommand() {
        Some((CHECK, found)) => Ok(Command::Check(root(found)?)),
        Some((GATES, found)) => Ok(Command::Gates(root(found)?)),
        Some((BOARD, found)) => Ok(Command::Board(root(found)?)),
        Some((MCP, found)) => Ok(Command::Mcp(root(found)?)),
        Some((UI, found)) => ui(found),
        Some((CONTEXT, found)) => context(found),
        Some((INTENT, _)) => Ok(Command::Intent),
        Some((AMENDMENTS, found)) => amendments(found),
        Some((TICKET, found)) => ticket(found),
        Some((HOOK, found)) => hook(found),
        _ => Err(Error::raw(
            ErrorKind::MissingSubcommand,
            "soroe needs a command",
        )),
    }
}

fn ui(found: &ArgMatches) -> Result<Command, Error> {
    Ok(Command::Ui {
        root: root(found)?,
        port: optional::<u16>(found, PORT)?.unwrap_or(soroe_ui::DEFAULT_PORT),
    })
}

fn context(found: &ArgMatches) -> Result<Command, Error> {
    let paths = AtLeastOne::from_vec(many::<String>(found, PATHS)?).ok_or_else(|| {
        Error::raw(
            ErrorKind::MissingRequiredArgument,
            "`context` needs at least one path",
        )
    })?;
    Ok(Command::Context {
        root: root(found)?,
        paths,
    })
}

fn amendments(found: &ArgMatches) -> Result<Command, Error> {
    Ok(Command::Amendments {
        root: root(found)?,
        revisions: Revisions {
            base: one::<Revision>(found, BASE)?,
            main: one::<Revision>(found, MAIN)?,
        },
    })
}

fn ticket(found: &ArgMatches) -> Result<Command, Error> {
    match found.subcommand() {
        Some((NEW, found)) => new_ticket(found),
        Some((STATUS, found)) => Ok(Command::TicketStatus {
            root: root(found)?,
            ticket: one::<TicketId>(found, TICKET_ID)?,
            status: one::<TicketStatus>(found, NEW_STATUS)?,
            reason: optional::<TextLine>(found, REASON)?,
        }),
        _ => Err(Error::raw(
            ErrorKind::MissingSubcommand,
            "`ticket` needs `new` or `status`",
        )),
    }
}

fn new_ticket(found: &ArgMatches) -> Result<Command, Error> {
    let done_when = AtLeastOne::from_vec(many::<TextLine>(found, DONE_WHEN)?).ok_or_else(|| {
        Error::raw(
            ErrorKind::MissingRequiredArgument,
            "`ticket new` needs `--done-when`",
        )
    })?;
    let draft = TicketDraft {
        title: one::<TextLine>(found, TITLE)?,
        scope: one::<ScopeId>(found, SCOPE)?,
        goal: one::<TextLine>(found, GOAL)?,
        done_when,
        decisions: many::<Vec<DecisionId>>(found, DECISIONS)?
            .into_iter()
            .flatten()
            .collect(),
        after: many::<Vec<TicketId>>(found, AFTER)?
            .into_iter()
            .flatten()
            .collect(),
    };
    Ok(Command::NewTicket {
        root: root(found)?,
        draft,
    })
}

fn hook(found: &ArgMatches) -> Result<Command, Error> {
    match found.subcommand() {
        Some((INSTALL, found)) => match found.subcommand() {
            Some((CLAUDE_CODE, found)) => Ok(Command::InstallClaudeCodeHook(root(found)?)),
            Some((GIT, found)) => Ok(Command::InstallGitHook(root(found)?)),
            _ => Err(Error::raw(
                ErrorKind::MissingSubcommand,
                "`hook install` needs `claude-code` or `git`",
            )),
        },
        Some((UNINSTALL, found)) => match found.subcommand() {
            Some((GIT, found)) => Ok(Command::UninstallGitHook(root(found)?)),
            _ => Err(Error::raw(
                ErrorKind::MissingSubcommand,
                "`hook uninstall` needs `git`",
            )),
        },
        Some((CLAUDE_CODE, found)) => Ok(Command::ClaudeCodeHook {
            unexpected: many::<String>(found, WORDS)?,
        }),
        Some((GIT, found)) => Ok(Command::GitHook(many::<String>(found, WORDS)?)),
        _ => Err(Error::raw(
            ErrorKind::MissingSubcommand,
            "`hook` needs `install`, `uninstall`, `claude-code` or `git`",
        )),
    }
}

fn root(found: &ArgMatches) -> Result<NamedRoot, Error> {
    optional::<PathBuf>(found, ROOT)
}

fn optional<T: Any + Clone + Send + Sync + 'static>(
    found: &ArgMatches,
    name: &str,
) -> Result<Option<T>, Error> {
    found
        .try_get_one::<T>(name)
        .map(|value| value.cloned())
        .map_err(|error| Error::raw(ErrorKind::InvalidValue, error.to_string()))
}

fn one<T: Any + Clone + Send + Sync + 'static>(found: &ArgMatches, name: &str) -> Result<T, Error> {
    optional::<T>(found, name)?.ok_or_else(|| {
        Error::raw(
            ErrorKind::MissingRequiredArgument,
            format!("`{name}` is needed"),
        )
    })
}

fn many<T: Any + Clone + Send + Sync + 'static>(
    found: &ArgMatches,
    name: &str,
) -> Result<Vec<T>, Error> {
    found
        .try_get_many::<T>(name)
        .map(|values| {
            values
                .map(|values| values.cloned().collect())
                .unwrap_or_default()
        })
        .map_err(|error| Error::raw(ErrorKind::InvalidValue, error.to_string()))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[String]) -> Result<Command, String> {
        parse_command(words).map_err(|error| error.to_string())
    }

    fn refused_naming(line: &[&str], named: &str) {
        match parse(&words(line)) {
            Ok(command) => panic!("{line:?} gave {command:?}"),
            Err(message) => assert!(message.contains(named), "{line:?}: {message}"),
        }
    }

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse(&words(&["check"])), Ok(Command::Check(None)));
        assert_eq!(
            parse(&words(&["gates", "--root", "/repo"])),
            Ok(Command::Gates(Some(PathBuf::from("/repo"))))
        );
        assert_eq!(parse(&words(&["board"])), Ok(Command::Board(None)));
        assert_eq!(parse(&words(&["intent"])), Ok(Command::Intent));
        assert_eq!(
            parse(&words(&["mcp", "--root", "/repo"])),
            Ok(Command::Mcp(Some(PathBuf::from("/repo"))))
        );
        refused_naming(&["mcp", "--stdio"], "--stdio");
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
                root: None,
                revisions: Revisions {
                    base: Revision::parse("abc123").unwrap(),
                    main: Revision::parse("origin/main").unwrap(),
                },
            })
        );
        refused_naming(&["amendments", "--base", "abc123"], "--main");
        refused_naming(&["amendments", "--main", "main"], "--base");
        refused_naming(
            &["amendments", "--main", "main", "--base", "main branch"],
            "`main branch` is not one",
        );
        refused_naming(
            &["amendments", "--main", "main", "--main", "main"],
            "--main",
        );
    }

    #[test]
    fn parses_the_hook_commands() {
        assert_eq!(
            parse(&words(&["hook", "install", "claude-code"])),
            Ok(Command::InstallClaudeCodeHook(None))
        );
        assert_eq!(
            parse(&words(&[
                "hook",
                "install",
                "claude-code",
                "--root",
                "/repo"
            ])),
            Ok(Command::InstallClaudeCodeHook(Some(PathBuf::from("/repo"))))
        );
        assert_eq!(
            parse(&words(&["hook", "install", "git", "--root", "/repo"])),
            Ok(Command::InstallGitHook(Some(PathBuf::from("/repo"))))
        );
        assert_eq!(
            parse(&words(&["hook", "uninstall", "git"])),
            Ok(Command::UninstallGitHook(None))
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
        refused_naming(&["hook", "install", "codex"], "codex");
        refused_naming(&["hook", "uninstall", "claude-code"], "claude-code");
        refused_naming(&["hook", "install", "claude-code", "--port", "1"], "--port");
        refused_naming(&["hook", "install"], "claude-code");
        refused_naming(&["hook"], "install");
        refused_naming(&["hook", "bogus"], "bogus");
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
                root: None,
                port: 7313
            })
        );
        assert_eq!(
            parse(&words(&["ui", "--port", "0", "--root", "/repo"])),
            Ok(Command::Ui {
                root: Some(PathBuf::from("/repo")),
                port: 0
            })
        );
        for port in ["65536", "+80", "http", ""] {
            refused_naming(
                &["ui", "--port", port],
                &format!(
                    "`{port}` is not a port: write a number from 0 to 65535, where 0 asks the system for a free one"
                ),
            );
        }
        assert!(parse(&words(&["ui", "--port", "-1"])).is_err());
        refused_naming(&["ui", "--host", "0.0.0.0"], "--host");
        refused_naming(&["ui", "--port", "1", "--port", "2"], "--port");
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
        assert_eq!(root, Some(PathBuf::from("/repo")));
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
            let message = format!("`{refused}` is not a decision id: write `D-0000`");
            assert!(
                decisions(value).is_err_and(|error| error.contains(&message)),
                "{value:?}"
            );
        }
        refused_naming(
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
                " T-0001",
            ],
            "` T-0001` is not a ticket id: write `T-0000`",
        );
        refused_naming(
            &[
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
            ],
            "` cross-cutting` is not a scope id: use lowercase letters, digits and hyphens",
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
                root: None,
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
        refused_naming(&["ticket", "new", "--foo"], "--foo");
        refused_naming(&["ticket", "new", "--foo", "bar"], "--foo");
        refused_naming(&["ticket", "status", "T-0009", "done", "--fast"], "--fast");
    }

    #[test]
    fn an_option_name_is_not_taken_as_the_value_of_another() {
        let complete = |title: &'static str| {
            parse(&words(&[
                "ticket",
                "new",
                "--title",
                title,
                "--scope",
                "cross-cutting",
                "--goal",
                "G",
                "--done-when",
                "D",
            ]))
        };
        assert!(complete("--scope").is_err());
        assert!(complete("--root").is_err());
        assert!(complete("-5 degrees").is_ok());
        refused_naming(&["ticket", "new", "--goal"], "--goal");
        assert!(
            parse(&words(&[
                "ticket",
                "status",
                "T-0009",
                "abandoned",
                "--reason",
                "--root",
                "/repo",
            ]))
            .is_err()
        );
        assert!(
            parse(&words(&[
                "ticket",
                "status",
                "T-0009",
                "abandoned",
                "--reason",
                "-x",
            ]))
            .is_ok()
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
        assert_eq!(root, Some(PathBuf::from("/repo")));
        let paths: Vec<&str> = paths.as_slice().iter().map(String::as_str).collect();
        assert_eq!(paths, ["./src//lib.rs", "docs"]);
    }

    #[test]
    fn refuses_a_context_command_without_a_path_or_with_a_wrong_option() {
        assert!(parse(&words(&["context"])).is_err());
        for wrong in [
            &["context", "a.rs", "--root"][..],
            &["context", "a.rs", "--fast", "x"],
            &["context", "a.rs", "--root", "/a", "--root", "/b"],
        ] {
            assert!(parse(&words(wrong)).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_context_path_is_kept_as_typed_until_the_root_is_known() {
        let Ok(Command::Context { root, paths }) =
            parse(&words(&["context", "../outside.rs", "/etc/passwd"]))
        else {
            panic!("not a context command");
        };
        assert_eq!(root, None);
        let paths: Vec<&str> = paths.as_slice().iter().map(String::as_str).collect();
        assert_eq!(paths, ["../outside.rs", "/etc/passwd"]);
    }

    #[test]
    fn a_double_dash_ends_the_options_of_a_context_command() {
        let Ok(Command::Context { root, paths }) = parse(&words(&[
            "context", "--root", "/repo", "--", "--odd.rs", "--root", "b",
        ])) else {
            panic!("not a context command");
        };
        assert_eq!(root, Some(PathBuf::from("/repo")));
        let paths: Vec<&str> = paths.as_slice().iter().map(String::as_str).collect();
        assert_eq!(paths, ["--odd.rs", "--root", "b"]);
        assert!(parse(&words(&["context", "--"])).is_err());
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for unknown in [
            &["deploy"][..],
            &["check", "--root"],
            &["check", "--fast"],
            &["check", "--root", "/a", "--root", "/b"],
            &["check", "extra"],
            &["intent", "--root", "/repo"],
            &["intent", "extra"],
        ] {
            assert!(parse(&words(unknown)).is_err(), "{unknown:?}");
        }
    }

    #[test]
    fn something_to_print_carries_the_exit_code_of_what_it_says() {
        for (line, code) in [
            (&[][..], 0),
            (&["--help"], 0),
            (&["--version"], 0),
            (&["help", "ticket", "new"], 0),
            (&["ticket", "new", "-h"], 0),
            (&["ticket"], 2),
            (&["deploy"], 2),
            (&["check", "--fast"], 2),
        ] {
            let Parsed::Print(printed) = super::parse(&words(line)) else {
                panic!("{line:?} was not something to print");
            };
            assert_eq!(printed.exit_code(), code, "{line:?}");
        }
    }

    #[test]
    fn a_hook_for_an_agent_or_git_is_never_refused() {
        for line in [
            &["hook", "claude-code", "-x"][..],
            &["hook", "claude-code", "--root", "/repo", "--"],
            &["hook", "git", "--x", "-y"],
        ] {
            assert!(
                matches!(super::parse(&words(line)), Parsed::Run(_)),
                "{line:?}"
            );
        }
        assert_eq!(
            a_hook_that_must_not_fail(&words(&["hook", "git", "a", "b"])),
            Some(Command::GitHook(words(&["a", "b"])))
        );
        assert_eq!(
            a_hook_that_must_not_fail(&words(&["hook", "install"])),
            None
        );
    }
}
