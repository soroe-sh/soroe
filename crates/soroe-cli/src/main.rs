mod arguments;
mod grammar;
mod presentation;

use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{self, Path, PathBuf};
use std::process::ExitCode;

use soroe_core::application::{self, FoundRoot, Report, RootRequest, SourceUnavailable};
use soroe_core::infrastructure::{Checkouts, KnowledgeFiles, StandardInput, SystemClock};

use arguments::{Command, NamedRoot, Parsed};
use presentation::Outcome;

const EXIT_PROBLEM_FOUND: u8 = 1;
const EXIT_COULD_NOT_RUN: u8 = 2;

fn main() -> ExitCode {
    let raw: Vec<OsString> = env::args_os().skip(1).collect();
    let Ok(words) = raw
        .iter()
        .map(|word| word.to_str().map(str::to_string).ok_or(()))
        .collect::<Result<Vec<String>, ()>>()
    else {
        eprintln!("soroe: an argument is not UTF-8, and soroe reads paths and words as UTF-8");
        return ExitCode::from(EXIT_COULD_NOT_RUN);
    };
    let command = match arguments::parse(&words) {
        Parsed::Run(command) => command,
        Parsed::Print(printed) => {
            printed.print();
            return ExitCode::from(printed.exit_code());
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
        Command::Context { root, paths } => {
            let found = root_of(root)?;
            let paths = application::paths_given(&checkouts(), &found, paths.as_slice())
                .map_err(|refused| SourceUnavailable(refused.to_string()))?;
            presentation::contexts(application::contexts_of(
                &KnowledgeFiles::at(&found.directory),
                &paths,
            ))?
        }
        Command::Intent => presentation::intent(&application::check_intent_record(&StandardInput)?),
        Command::NewTicket { root, draft } => {
            let root = absolute(root_directory(root)?);
            let files = KnowledgeFiles::at(&root);
            let created = application::open_ticket(&SystemClock, &files, draft.clone());
            presentation::ticket_created(&root, created)?
        }
        Command::TicketStatus {
            root,
            ticket,
            status,
            reason,
        } => {
            let root = absolute(root_directory(root)?);
            let files = KnowledgeFiles::at(&root);
            let recorded =
                application::change_ticket_status(&files, ticket, *status, reason.clone());
            presentation::ticket_status(&root, recorded)?
        }
        Command::Mcp(root) => serve_over_mcp(&root_directory(root)?)?,
        Command::Ui { root, port } => serve_the_page(&root_directory(root)?, *port)?,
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

fn report_on(root: &NamedRoot) -> Result<Report, SourceUnavailable> {
    application::check(&KnowledgeFiles::at(root_directory(root)?))
}

const CEILING_DIRECTORIES: &str = "GIT_CEILING_DIRECTORIES";

fn checkouts() -> Checkouts {
    Checkouts::bounded_by(
        env::var_os(CEILING_DIRECTORIES)
            .map(|ceilings| env::split_paths(&ceilings).collect::<Vec<_>>())
            .unwrap_or_default(),
    )
}

fn root_of(named: &NamedRoot) -> Result<FoundRoot, SourceUnavailable> {
    let request = match named {
        Some(directory) => RootRequest::Named(directory.clone()),
        None => RootRequest::FromHere(env::current_dir().map_err(|error| {
            SourceUnavailable(format!(
                "cannot tell which directory soroe runs in, so it cannot find the repository: {error}. Name its root with `--root <dir>`"
            ))
        })?),
    };
    application::find_root(&checkouts(), request)
        .map_err(|no_root| SourceUnavailable(no_root.to_string()))
}

fn absolute(directory: PathBuf) -> PathBuf {
    path::absolute(&directory).unwrap_or(directory)
}

fn root_directory(named: &NamedRoot) -> Result<PathBuf, SourceUnavailable> {
    root_of(named).map(|found| found.directory)
}
