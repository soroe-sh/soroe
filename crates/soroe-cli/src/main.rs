mod arguments;
mod presentation;

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::process::ExitCode;

use soroe_core::application::{self, Report, SourceUnavailable};
use soroe_core::infrastructure::{
    Checkouts, KnowledgeFiles, MemoryPlaces, SessionFiles, StandardInput, SystemClock,
    replace_whole_file,
};
use soroe_hooks::claude_code;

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
        Command::InstallHook(root) => install_the_claude_code_hook(root)?,
        Command::ClaudeCodeHook { unexpected } => {
            answer_the_claude_code_hook(unexpected);
            presentation::served()
        }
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

const SESSION_MEMORY: &str = "SOROE_SESSION_MEMORY";
const RUNTIME_DIRECTORY: &str = "XDG_RUNTIME_DIR";
const STATE_HOME: &str = "XDG_STATE_HOME";
const HOME: &str = "HOME";
const LOCAL_APP_DATA: &str = "LOCALAPPDATA";

fn answer_the_claude_code_hook(unexpected: &[String]) {
    let memory = session_memory();
    let answered = panic::catch_unwind(AssertUnwindSafe(|| {
        let mut bytes = Vec::new();
        if let Err(error) = io::stdin().lock().read_to_end(&mut bytes) {
            return claude_code::HookAnswer::silent(vec![format!(
                "cannot read standard input: {error}"
            )]);
        }
        let Ok(input) = String::from_utf8(bytes) else {
            return claude_code::HookAnswer::silent(vec![
                "standard input is not UTF-8".to_string(),
            ]);
        };
        claude_code::answer(&input, &Checkouts, &memory)
    }));
    let diagnostics = match answered {
        Ok(answer) => {
            let mut output = io::stdout().lock();
            let printed = output
                .write_all(answer.stdout.as_bytes())
                .and_then(|()| output.flush());
            drop(output);
            panic::catch_unwind(AssertUnwindSafe(move || match printed {
                Ok(()) => answer.written(),
                Err(error) => answer.not_written(&error.to_string()),
            }))
            .unwrap_or_else(|_| vec!["the hook stopped on an internal error".to_string()])
        }
        Err(_) => vec!["the hook stopped on an internal error".to_string()],
    };
    let mut errors = io::stderr().lock();
    for word in unexpected {
        let _ = writeln!(errors, "soroe hook: ignored the argument `{word}`");
    }
    for diagnostic in &diagnostics {
        let _ = writeln!(errors, "soroe hook: {diagnostic}");
    }
}

fn session_memory() -> SessionFiles {
    match env::var_os(SESSION_MEMORY).filter(|directory| !directory.is_empty()) {
        Some(directory) => SessionFiles::at(directory),
        None => SessionFiles::by_default(&MemoryPlaces {
            runtime_directory: env::var_os(RUNTIME_DIRECTORY),
            state_home: env::var_os(STATE_HOME),
            home: env::var_os(HOME),
            local_app_data: env::var_os(LOCAL_APP_DATA),
        }),
    }
}

fn install_the_claude_code_hook(root: &Path) -> Result<Outcome, SourceUnavailable> {
    if !root.is_dir() {
        return Err(SourceUnavailable(format!(
            "{} is not a directory, so there is no repository to add the hook to. Nothing was written",
            root.display()
        )));
    }
    let settings = root.join(claude_code::SETTINGS_FILE);
    let shown = settings.display().to_string();
    let existing = match fs::read_to_string(&settings) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(SourceUnavailable(format!(
                "cannot read {shown}: {error}. Nothing was written"
            )));
        }
    };
    let installation = claude_code::install(existing.as_deref()).map_err(|refusal| {
        SourceUnavailable(format!(
            "{shown} was left as it is, because {refusal}. Correct the file and run the command again"
        ))
    })?;
    if installation.change != claude_code::Change::Unchanged {
        if let Some(directory) = settings.parent() {
            fs::create_dir_all(directory).map_err(|error| {
                SourceUnavailable(format!("cannot create {}: {error}", directory.display()))
            })?;
        }
        replace_whole_file(&settings, &installation.text).map_err(|error| {
            SourceUnavailable(format!(
                "cannot write {shown}: {error}. The file was left as it was"
            ))
        })?;
    }
    Ok(presentation::hook_installed(
        claude_code::installation_report(
            &shown,
            &installation,
            Checkouts::is_checkout_with_knowledge(root),
        ),
    ))
}

fn report_on(root: &Path) -> Result<Report, SourceUnavailable> {
    application::check(&KnowledgeFiles::at(root))
}
