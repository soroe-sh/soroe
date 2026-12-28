mod arguments;
mod grammar;
mod presentation;
mod set_up_report;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::{self, Path, PathBuf};
use std::process::ExitCode;

use soroe_core::application::{
    self, FoundRoot, HarnessHook, NoRoot, Report, RepositoryLayout, RepositoryToSetUp, RootRequest,
    SourceUnavailable, Surroundings,
};
use soroe_core::domain::{MessageSource, SESSION_VARIABLE, SetUpRequest};
use soroe_core::infrastructure::{
    Checkouts, CommitMessageFile, EnvironmentFile, Git, GitHistory, GitHookFiles, KnowledgeFiles,
    MemoryPlaces, SearchPath, SessionFiles, StandardInput, SystemClock, WorkingTreeFiles,
    replace_whole_file,
};
use soroe_hooks::claude_code;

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
        let is_a_hook = raw.first().is_some_and(|word| word == "hook");
        return if is_a_hook {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(EXIT_COULD_NOT_RUN)
        };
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
        Command::Init {
            root,
            request,
            dry_run,
        } => set_up(root, request, *dry_run)?,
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
        Command::Amendments { root, revisions } => {
            let root = root_directory(root)?;
            presentation::amendments(application::review_amendments(
                &KnowledgeFiles::at(&root),
                &GitHistory::at(&root),
                &StandardInput,
                revisions,
            ))?
        }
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
        Command::InstallClaudeCodeHook(root) => {
            install_the_claude_code_hook(&root_directory(root)?)?
        }
        Command::InstallGitHook(root) => {
            let root = root_directory(root)?;
            presentation::git_hook_installed(application::install_git_hook(
                &Git::in_directory(&root),
                &GitHookFiles,
            ))?
        }
        Command::UninstallGitHook(root) => {
            let root = root_directory(root)?;
            presentation::git_hook_removed(application::uninstall_git_hook(
                &Git::in_directory(&root),
                &GitHookFiles,
            ))?
        }
        Command::GitHook(words) => {
            answer_the_git_hook(words);
            presentation::served()
        }
        Command::ClaudeCodeHook { unexpected } => {
            answer_the_claude_code_hook(unexpected);
            presentation::served()
        }
    })
}

const PATH: &str = "PATH";
const COMMIT_OF_SOROE: Option<&str> = option_env!("SOROE_COMMIT");

fn set_up(
    named: &NamedRoot,
    request: &SetUpRequest,
    dry_run: bool,
) -> Result<Outcome, SourceUnavailable> {
    let root = absolute(working_tree_top(named)?);
    let tree = WorkingTreeFiles::at(&root);
    let knowledge = KnowledgeFiles::at(&root);
    let git = Git::in_directory(&root);
    let claude_code = claude_code::ProjectSettings::in_tree(&tree);
    let harnesses: [&dyn HarnessHook; 1] = [&claude_code];
    let programs = SearchPath::from(env::var_os(PATH));
    let repository = RepositoryToSetUp {
        tree: &tree,
        knowledge: &knowledge,
        git: &git,
        hook_files: &GitHookFiles,
        harnesses: &harnesses,
        programs: &programs,
        soroe_commit: COMMIT_OF_SOROE,
    };
    let planned = match repository.plan(request) {
        Ok(planned) => planned,
        Err(not_possible) => return set_up_report::not_possible(&root, not_possible),
    };
    if dry_run {
        return Ok(set_up_report::planned(&root, &planned));
    }
    set_up_report::done(&root, repository.carry_out(planned))
}

fn working_tree_top(named: &NamedRoot) -> Result<PathBuf, SourceUnavailable> {
    let layout = checkouts();
    let Some(directory) = named else {
        let here = env::current_dir().map_err(|error| {
            SourceUnavailable(format!(
                "cannot tell which directory soroe runs in: {error}. Name the root with `--root <dir>`"
            ))
        })?;
        return match application::find_root(&layout, RootRequest::FromHere(here)) {
            Ok(found) => Ok(found.directory),
            Err(NoRoot::Outside { start, .. }) => Err(set_up_report::not_a_working_tree(&start)),
            Err(NoRoot::InGitDirectory {
                start,
                git_directory,
            }) => Err(set_up_report::in_the_git_directory(
                &start,
                false,
                &git_directory,
            )),
            Err(no_root) => Err(SourceUnavailable(no_root.to_string())),
        };
    };
    let found = application::find_root(&layout, RootRequest::Named(directory.clone()))
        .map_err(|no_root| SourceUnavailable(no_root.to_string()))?;
    match layout.surroundings(&found.directory) {
        Surroundings::Checkout { standpoint, .. } if standpoint.is_the_root() => {
            Ok(found.directory)
        }
        Surroundings::Checkout { top, .. } => Err(set_up_report::below_the_top(directory, &top)),
        Surroundings::GitDirectory(git_directory) => Err(set_up_report::in_the_git_directory(
            directory,
            true,
            &git_directory,
        )),
        Surroundings::NoCheckout { .. } => Err(set_up_report::not_a_working_tree(directory)),
    }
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

const CLAUDE_ENV_FILE: &str = "CLAUDE_ENV_FILE";

fn answer_the_git_hook(words: &[String]) {
    let answered = panic::catch_unwind(AssertUnwindSafe(|| {
        let call = match arguments::git_hook_call(words) {
            Ok(call) => call,
            Err(reason) => return vec![reason],
        };
        let mut diagnostics: Vec<String> = call
            .unexpected
            .iter()
            .map(|word| format!("ignored the argument `{word}`"))
            .collect();
        let session =
            env::var_os(SESSION_VARIABLE).map(|value| value.to_string_lossy().into_owned());
        let marked = application::mark_commit_message(
            &CommitMessageFile::at(&call.message_file),
            &Git::from_the_path(),
            session.as_deref(),
            &MessageSource::from_hook_argument(call.source.as_deref()),
        );
        diagnostics.extend(presentation::git_hook_diagnostic(&marked));
        diagnostics
    }));
    let diagnostics =
        answered.unwrap_or_else(|_| vec!["the hook stopped on an internal error".to_string()]);
    let mut errors = io::stderr().lock();
    for diagnostic in &diagnostics {
        let _ = writeln!(errors, "soroe hook git: {diagnostic}");
    }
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
        claude_code::answer(
            &input,
            &checkouts(),
            &memory,
            &EnvironmentFile::named(env::var_os(CLAUDE_ENV_FILE)),
        )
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
