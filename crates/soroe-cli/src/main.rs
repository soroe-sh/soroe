mod arguments;
mod presentation;

use std::env;
use std::io::{self, Write};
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
            let created = application::open_ticket(&SystemClock, &files, draft.clone());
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
                application::change_ticket_status(&files, ticket, *status, reason.clone());
            presentation::ticket_status(recorded)?
        }
        Command::Mcp(root) => serve_over_mcp(root)?,
        Command::Ui { root, port } => serve_the_page(root, *port)?,
        Command::Version => presentation::version(soroe_core::VERSION),
        Command::Help => presentation::help(arguments::USAGE),
    })
}

fn serve_over_mcp(root: &Path) -> Result<Outcome, SourceUnavailable> {
    let files = KnowledgeFiles::at(root);
    let toolbox = soroe_mcp::Toolbox::working(&files, &SystemClock, &files);
    soroe_mcp::serve(
        &toolbox,
        io::stdin().lock(),
        io::stdout().lock(),
        io::stderr(),
    )
    .map_err(|error| SourceUnavailable(format!("mcp: cannot go on serving: {error}")))?;
    Ok(presentation::served())
}

fn serve_the_page(root: &Path, port: u16) -> Result<Outcome, SourceUnavailable> {
    let server = soroe_ui::LocalServer::bind(port).map_err(|error| {
        SourceUnavailable(format!(
            "ui: cannot listen on 127.0.0.1 port {port}: {error}"
        ))
    })?;
    let mut output = io::stdout().lock();
    writeln!(output, "{}", server.url())
        .and_then(|()| output.flush())
        .map_err(|error| SourceUnavailable(format!("ui: cannot print the address: {error}")))?;
    drop(output);
    server.serve(&KnowledgeFiles::at(root))
}

fn report_on(root: &Path) -> Result<Report, SourceUnavailable> {
    application::check(&KnowledgeFiles::at(root))
}
