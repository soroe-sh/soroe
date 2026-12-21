mod arguments;
mod presentation;

use std::env;
use std::path::Path;
use std::process::ExitCode;

use soroe_core::application::{self, Report, SourceUnavailable};
use soroe_core::infrastructure::{KnowledgeFiles, StandardInput, SystemClock};

use arguments::Command;
use presentation::Outcome;

const EXIT_PROBLEM_FOUND: u8 = 1;
const EXIT_COULD_NOT_RUN: u8 = 2;

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let command = match arguments::parse(&words) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("soroe: {message}\n\n{}", arguments::USAGE);
            return ExitCode::from(EXIT_COULD_NOT_RUN);
        }
    };
    match run(&command) {
        Ok(outcome) => {
            print!("{}", outcome.text);
            if outcome.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(EXIT_PROBLEM_FOUND)
            }
        }
        Err(error) => {
            eprintln!("soroe: {error}");
            ExitCode::from(EXIT_COULD_NOT_RUN)
        }
    }
}

fn run(command: &Command) -> Result<Outcome, SourceUnavailable> {
    Ok(match command {
        Command::Check(root) => presentation::check(&report_on(root)?),
        Command::Gates(root) => presentation::gates(&report_on(root)?),
        Command::Board(root) => presentation::board(&report_on(root)?),
        Command::Context { root, paths } => presentation::contexts(application::contexts_of(
            &KnowledgeFiles::at(root),
            paths.as_slice(),
        ))?,
        Command::Intent => presentation::intent(&application::check_intent_record(&StandardInput)?),
        Command::NewTicket { root, draft } => {
            let files = KnowledgeFiles::at(root);
            let created = application::open_ticket(&files, &SystemClock, &files, draft.clone());
            presentation::ticket_created(created)?
        }
        Command::TicketStatus {
            root,
            ticket,
            status,
            reason,
        } => {
            let files = KnowledgeFiles::at(root);
            let recorded =
                application::change_ticket_status(&files, &files, ticket, *status, reason.clone());
            presentation::ticket_status(recorded)?
        }
        Command::Version => presentation::version(soroe_core::VERSION),
        Command::Help => presentation::help(arguments::USAGE),
    })
}

fn report_on(root: &Path) -> Result<Report, SourceUnavailable> {
    application::check(&KnowledgeFiles::at(root))
}
