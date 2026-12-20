use std::path::PathBuf;

pub const USAGE: &str = "\
soroe keeps a team's decisions aligned with what its agents do.

Usage:
  soroe check [--root <dir>]   Check the knowledge files under docs/
  soroe gates [--root <dir>]   List the gates and when each was last seen failing
  soroe board [--root <dir>]   List the tickets by status
  soroe intent                 Check that a pull request description, read on standard
                               input, carries the intent record
  soroe --version
  soroe --help

`--root` is the repository to read. It defaults to the current directory.

Exit codes: 0 when everything holds, 1 when a problem was found, 2 when the command could
not run: a usage error, an unreadable repository or unreadable standard input.";

const CURRENT_DIRECTORY: &str = ".";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Check(PathBuf),
    Gates(PathBuf),
    Board(PathBuf),
    Intent,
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
        "check" => Command::Check,
        "gates" => Command::Gates,
        "board" => Command::Board,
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
