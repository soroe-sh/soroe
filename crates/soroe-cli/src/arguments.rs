use std::any::Any;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{ArgMatches, Error};
use soroe_core::domain::{
    AtLeastOne, DecisionId, ScopeId, TextLine, TicketDraft, TicketId, TicketStatus,
};

use crate::grammar::{self, *};

const EXIT_COULD_NOT_RUN: u8 = 2;
const EXIT_NOTHING_TO_REFUSE: u8 = 0;

pub type NamedRoot = Option<PathBuf>;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Check(NamedRoot),
    Gates(NamedRoot),
    Board(NamedRoot),
    Intent,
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
        _ => match parse_command(words) {
            Ok(command) => Parsed::Run(command),
            Err(error) => Parsed::Print(Printed::Clap(error)),
        },
    }
}

fn parse_command(words: &[String]) -> Result<Command, Error> {
    let arguments = std::iter::once(NAME.to_string()).chain(words.iter().cloned());
    let matches = grammar::command().try_get_matches_from(arguments)?;
    match matches.subcommand() {
        Some((CHECK, found)) => Ok(Command::Check(root(found)?)),
        Some((GATES, found)) => Ok(Command::Gates(root(found)?)),
        Some((BOARD, found)) => Ok(Command::Board(root(found)?)),
        Some((INTENT, _)) => Ok(Command::Intent),
        Some((TICKET, found)) => ticket(found),
        _ => Err(defect("a command is required and none was matched")),
    }
}

fn defect(what: &str) -> Error {
    Error::raw(
        ErrorKind::InvalidValue,
        format!("this is a defect of soroe, not a mistake of yours: {what}\n"),
    )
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
}
