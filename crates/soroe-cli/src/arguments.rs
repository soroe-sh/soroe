use std::any::Any;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{ArgMatches, Error};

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
        _ => Err(defect("a command is required and none was matched")),
    }
}

fn defect(what: &str) -> Error {
    Error::raw(
        ErrorKind::InvalidValue,
        format!("this is a defect of soroe, not a mistake of yours: {what}\n"),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[String]) -> Result<Command, String> {
        parse_command(words).map_err(|error| error.to_string())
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
