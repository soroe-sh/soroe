use std::any::Any;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{ArgMatches, Error};
use soroe_core::application::Revisions;
use soroe_core::domain::{
    AtLeastOne, DecisionId, Forge, Harness, Owner, Revision, ScopeId, SetUpRequest, TextLine,
    TicketDraft, TicketId, TicketStatus,
};

use crate::grammar::{self, *};

const PREPARE_COMMIT_MESSAGE: &str = "prepare-commit-msg";
const END_OF_OPTIONS: &str = "--";
const LONG_OPTION: &str = "--";
const ROOT_OPTION: &str = "--root";
const HELP_SHORT: &str = "-h";
const EXIT_COULD_NOT_RUN: u8 = 2;
const EXIT_NOTHING_TO_REFUSE: u8 = 0;

pub type NamedRoot = Option<PathBuf>;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Init {
        root: NamedRoot,
        request: SetUpRequest,
        dry_run: bool,
    },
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
pub enum Printed {
    Help(String),
    Clap(Error),
}

impl Printed {
    pub fn print(&self) {
        match self {
            Self::Help(text) => print!("{text}"),
            Self::Clap(error) => {
                let _ = error.print();
            }
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Clap(error) if error.use_stderr() => EXIT_COULD_NOT_RUN,
            Self::Help(_) | Self::Clap(_) => EXIT_NOTHING_TO_REFUSE,
        }
    }
}

#[derive(Debug)]
pub enum Parsed {
    Run(Command),
    Print(Printed),
}

pub fn parse(words: &[String]) -> Parsed {
    match words {
        [] => Parsed::Print(Printed::Help(
            grammar::command().render_long_help().to_string(),
        )),
        [hook, name, rest @ ..] if hook == HOOK && name == CLAUDE_CODE => {
            Parsed::Run(Command::ClaudeCodeHook {
                unexpected: rest.to_vec(),
            })
        }
        [hook, name, rest @ ..] if hook == HOOK && name == GIT => {
            Parsed::Run(Command::GitHook(rest.to_vec()))
        }
        _ => match parse_command(words) {
            Ok(command) => Parsed::Run(command),
            Err(error) => Parsed::Print(Printed::Clap(error)),
        },
    }
}

fn options_before_the_paths(words: &[String]) -> Vec<String> {
    let [command, rest @ ..] = words else {
        return Vec::new();
    };
    if command != CONTEXT {
        return words.to_vec();
    }
    let mut options = vec![command.clone()];
    let mut paths = Vec::new();
    let mut ended = false;
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        if word == END_OF_OPTIONS {
            ended = true;
            paths.extend(rest.by_ref().cloned());
        } else if word == ROOT_OPTION {
            options.push(word.clone());
            match rest.next() {
                Some(directory) => options.push(directory.clone()),
                None => return options,
            }
        } else if word.starts_with(LONG_OPTION) || word == HELP_SHORT {
            options.push(word.clone());
        } else {
            paths.push(word.clone());
        }
    }
    if ended || !paths.is_empty() {
        options.push(END_OF_OPTIONS.to_string());
        options.extend(paths);
    }
    options
}

fn parse_command(words: &[String]) -> Result<Command, Error> {
    let arguments = std::iter::once(NAME.to_string()).chain(options_before_the_paths(words));
    let matches = grammar::command().try_get_matches_from(arguments)?;
    match matches.subcommand() {
        Some((INIT, found)) => init(found),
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
        _ => Err(defect("a command is required and none was matched")),
    }
}

fn defect(what: &str) -> Error {
    Error::raw(
        ErrorKind::InvalidValue,
        format!("this is a defect of soroe, not a mistake of yours: {what}\n"),
    )
}

fn init(found: &ArgMatches) -> Result<Command, Error> {
    let mut harnesses = many::<Harness>(found, HARNESS)?;
    harnesses.sort();
    harnesses.dedup();
    let mut owners = Vec::new();
    for owner in many::<Owner>(found, OWNER)? {
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }
    Ok(Command::Init {
        root: root(found)?,
        request: SetUpRequest {
            owners,
            harnesses,
            forge: optional::<Forge>(found, FORGE)?,
        },
        dry_run: found.get_flag(DRY_RUN),
    })
}

fn ui(found: &ArgMatches) -> Result<Command, Error> {
    Ok(Command::Ui {
        root: root(found)?,
        port: optional::<u16>(found, PORT)?.unwrap_or(soroe_ui::DEFAULT_PORT),
    })
}

fn context(found: &ArgMatches) -> Result<Command, Error> {
    let paths = AtLeastOne::from_vec(many::<String>(found, PATHS)?)
        .ok_or_else(|| defect("`context` is required to have a path and has none"))?;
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
        _ => Err(defect(
            "`ticket` is required to have a subcommand and has none",
        )),
    }
}

fn new_ticket(found: &ArgMatches) -> Result<Command, Error> {
    let done_when = AtLeastOne::from_vec(many::<TextLine>(found, DONE_WHEN)?)
        .ok_or_else(|| defect("`ticket new` is required to have `--done-when` and has none"))?;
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
            _ => Err(defect(
                "`hook install` is required to have a subcommand and has none",
            )),
        },
        Some((UNINSTALL, found)) => match found.subcommand() {
            Some((GIT, found)) => Ok(Command::UninstallGitHook(root(found)?)),
            Some((CLAUDE_CODE, _)) => Err(Error::raw(
                ErrorKind::InvalidSubcommand,
                format!("{UNINSTALL_CLAUDE_CODE_REFUSAL}\n"),
            )),
            _ => Err(defect(
                "`hook uninstall` is required to have a subcommand and has none",
            )),
        },
        Some((CLAUDE_CODE, _)) => Ok(Command::ClaudeCodeHook {
            unexpected: Vec::new(),
        }),
        Some((GIT, _)) => Ok(Command::GitHook(Vec::new())),
        _ => Err(defect(
            "`hook` is required to have a subcommand and has none",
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
        defect(&format!(
            "`{name}` is required to have a value and has none"
        ))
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
        match parse_command(&words(line)) {
            Ok(command) => panic!("{line:?} gave {command:?}"),
            Err(error) => {
                assert!(error.use_stderr(), "{line:?} is not a usage error");
                let message = error.to_string();
                assert!(message.contains(named), "{line:?}: {message}");
            }
        }
    }

    fn run(line: &[&str]) -> Command {
        match super::parse(&words(line)) {
            Parsed::Run(command) => command,
            Parsed::Print(printed) => panic!("{line:?} printed {printed:?}"),
        }
    }

    fn paths_of(line: &[&str]) -> (NamedRoot, Vec<String>) {
        let Ok(Command::Context { root, paths }) = parse(&words(line)) else {
            panic!("{line:?} is not a context command");
        };
        (root, paths.as_slice().to_vec())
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
    fn parses_the_init_command() {
        assert_eq!(
            parse(&words(&["init"])),
            Ok(Command::Init {
                root: None,
                request: SetUpRequest::default(),
                dry_run: false
            })
        );
        assert_eq!(
            parse(&words(&[
                "init",
                "--owner",
                "ana",
                "--owner",
                "acme/core",
                "--owner",
                "ana",
                "--owner",
                "Ana",
                "--harness",
                "claude-code",
                "--forge",
                "github",
                "--dry-run",
                "--root",
                "/repo"
            ])),
            Ok(Command::Init {
                root: Some(PathBuf::from("/repo")),
                request: SetUpRequest {
                    owners: vec![
                        Owner::parse("ana").unwrap(),
                        Owner::parse("acme/core").unwrap()
                    ],
                    harnesses: vec![Harness::ClaudeCode],
                    forge: Some(Forge::GitHub),
                },
                dry_run: true
            })
        );
        refused_naming(
            &["init", "--owner", "@ana"],
            "`@ana` is not an owner: write the login without `@`, as `ana`",
        );
        refused_naming(
            &["init", "--harness", "codex"],
            "`codex` is not a harness soroe has a hook for: write claude-code",
        );
        refused_naming(
            &["init", "--forge", "gitlab"],
            "`gitlab` is not a forge soroe supports yet: write github",
        );
        refused_naming(
            &["init", "--owner", "--dry-run"],
            "is the name of an option",
        );
        refused_naming(
            &["init", "--forge", "github", "--forge", "github"],
            "--forge",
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
            run(&["hook", "claude-code"]),
            Command::ClaudeCodeHook {
                unexpected: Vec::new()
            }
        );
        assert_eq!(run(&["hook", "git"]), Command::GitHook(Vec::new()));
        refused_naming(&["hook", "install", "codex"], "codex");
        refused_naming(
            &["hook", "uninstall", "claude-code"],
            "the hook of `claude-code` is removed from .claude/settings.json by hand",
        );
        refused_naming(&["hook", "uninstall", "codex"], "<git>");
        refused_naming(&["hook", "install", "claude-code", "--port", "1"], "--port");
        refused_naming(&["hook", "install"], "<claude-code|git>");
        refused_naming(&["hook"], "<install|uninstall|claude-code|git>");
        refused_naming(&["hook", "bogus"], "<install|uninstall|claude-code|git>");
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
        refused_naming(
            &["ui", "--port", "-1"],
            "`-1` is not a port: write a number from 0 to 65535",
        );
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
        let with = |extra: &[&'static str]| {
            let mut line = complete.to_vec();
            line.extend(extra);
            line
        };
        let without = |option: &str| {
            let at = complete.iter().position(|word| *word == option).unwrap();
            let mut line = complete.to_vec();
            line.drain(at..at + 2);
            line
        };
        refused_naming(&["ticket"], "<new|status>");
        refused_naming(&["ticket", "close"], "<new|status>");
        refused_naming(&["ticket", "close"], "close");
        refused_naming(&without("--done-when"), "--done-when");
        refused_naming(&without("--title"), "--title");
        refused_naming(&with(&["--title", "U"]), "--title");
        refused_naming(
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
            "needs one line of text",
        );
        refused_naming(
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
            "`Billing` is not a scope id",
        );
        refused_naming(&with(&["--decisions", "D-1"]), "`D-1` is not a decision id");
        refused_naming(&with(&["--after"]), "--after");
        refused_naming(&["ticket", "status"], "<TICKET_ID>");
        refused_naming(&["ticket", "status", "T-0009"], "needs-human");
        refused_naming(
            &["ticket", "status", "T-9", "done"],
            "`T-9` is not a ticket id",
        );
        refused_naming(
            &["ticket", "status", "T-0009", "doing"],
            "unknown status `doing`: use todo, in-progress, needs-human, done or abandoned",
        );
        refused_naming(
            &["ticket", "status", "T-0009", "done", "--fast", "x"],
            "--fast",
        );
        refused_naming(
            &["ticket", "status", "T-0009", "abandoned", "--reason"],
            "--reason",
        );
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
        assert!(
            complete("--scope")
                .is_err_and(|error| error.contains("`--scope` is the name of an option"))
        );
        assert!(
            complete("--root")
                .is_err_and(|error| error.contains("`--root` is the name of an option"))
        );
        assert!(complete("-5 degrees").is_ok());
        refused_naming(&["ticket", "new", "--goal"], "--goal");
        refused_naming(
            &[
                "ticket",
                "status",
                "T-0009",
                "abandoned",
                "--reason",
                "--root",
            ],
            "`--root` is the name of an option, not a value",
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
        assert_eq!(
            paths_of(&["context", "./src//lib.rs", "--root", "/repo", "docs"]),
            (
                Some(PathBuf::from("/repo")),
                words(&["./src//lib.rs", "docs"])
            )
        );
    }

    #[test]
    fn a_word_that_begins_with_one_dash_is_a_context_path() {
        for line in [
            &["context", "-x.rs"][..],
            &["context", "-5"],
            &["context", "-"],
            &["context", "-hx"],
        ] {
            assert_eq!(paths_of(line), (None, words(&line[1..])), "{line:?}");
        }
        assert_eq!(
            paths_of(&["context", "a.rs", "-f"]),
            (None, words(&["a.rs", "-f"]))
        );
        assert_eq!(
            paths_of(&["context", "-a", "--root", "/repo", "b", "-c"]),
            (Some(PathBuf::from("/repo")), words(&["-a", "b", "-c"]))
        );
        assert_eq!(
            paths_of(&["context", "--root", "/repo", "-a"]),
            (Some(PathBuf::from("/repo")), words(&["-a"]))
        );
        assert_eq!(
            paths_of(&["context", "a", "-b", "--root", "-odd"]),
            (Some(PathBuf::from("-odd")), words(&["a", "-b"]))
        );
    }

    #[test]
    fn the_options_of_context_are_still_options_among_the_paths() {
        refused_naming(&["context", "a.rs", "--fast", "x"], "--fast");
        refused_naming(&["context", "-x.rs", "--fast"], "--fast");
        refused_naming(&["context", "a.rs", "--root"], "--root");
        refused_naming(&["context", "-x", "--root"], "--root");
        refused_naming(
            &["context", "a.rs", "--root", "/a", "-b", "--root", "/b"],
            "--root",
        );
        assert!(matches!(
            super::parse(&words(&["context", "-h"])),
            Parsed::Print(Printed::Clap(error)) if !error.use_stderr()
        ));
        assert!(matches!(
            super::parse(&words(&["context", "-x", "--help"])),
            Parsed::Print(Printed::Clap(error)) if !error.use_stderr()
        ));
    }

    #[test]
    fn refuses_a_context_command_without_a_path() {
        refused_naming(&["context"], "<PATH>");
        refused_naming(&["context", "--root", "/repo"], "<PATH>");
    }

    #[test]
    fn a_context_path_is_kept_as_typed_until_the_root_is_known() {
        assert_eq!(
            paths_of(&["context", "../outside.rs", "/etc/passwd"]),
            (None, words(&["../outside.rs", "/etc/passwd"]))
        );
    }

    #[test]
    fn a_double_dash_ends_the_options_of_a_context_command() {
        assert_eq!(
            paths_of(&[
                "context", "--root", "/repo", "--", "--odd.rs", "--root", "b"
            ]),
            (
                Some(PathBuf::from("/repo")),
                words(&["--odd.rs", "--root", "b"])
            )
        );
        refused_naming(&["context", "--"], "<PATH>");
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
    fn a_hook_for_an_agent_or_git_gets_every_word_that_follows_it() {
        for rest in [
            &["--help"][..],
            &["-h"],
            &["help"],
            &["--"],
            &["--version"],
            &["-V"],
            &["-x"],
            &["--root", "/repo", "--"],
            &["--", "prepare-commit-msg", "file", "message"],
            &["a", "b"],
            &[],
        ] {
            let mut line = vec!["hook", "claude-code"];
            line.extend(rest);
            assert_eq!(
                run(&line),
                Command::ClaudeCodeHook {
                    unexpected: words(rest)
                },
                "{line:?}"
            );
            let mut line = vec!["hook", "git"];
            line.extend(rest);
            assert_eq!(run(&line), Command::GitHook(words(rest)), "{line:?}");
        }
    }

    #[test]
    fn the_other_hook_commands_are_still_parsed_by_the_grammar() {
        assert!(matches!(
            super::parse(&words(&["hook", "install"])),
            Parsed::Print(_)
        ));
        assert!(matches!(
            super::parse(&words(&["hook", "help", "git"])),
            Parsed::Print(Printed::Clap(error)) if !error.use_stderr()
        ));
        assert!(matches!(
            super::parse(&words(&["help", "hook", "claude-code"])),
            Parsed::Print(Printed::Clap(error)) if !error.use_stderr()
        ));
    }
}
