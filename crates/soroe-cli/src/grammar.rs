use std::ffi::OsStr;
use std::path::PathBuf;
use std::str::FromStr;

use clap::builder::TypedValueParser;
use clap::{Arg, ArgAction, Command as Node};
use soroe_core::domain::{
    DecisionId, Forge, Harness, Owner, Revision, SOROE_INSTALL, ScopeId, TextLine, TicketId,
    TicketStatus, UNTIL_A_RELEASE,
};

pub const NAME: &str = "soroe";
pub const INIT: &str = "init";
pub const CHECK: &str = "check";
pub const GATES: &str = "gates";
pub const BOARD: &str = "board";
pub const CONTEXT: &str = "context";
pub const INTENT: &str = "intent";
pub const AMENDMENTS: &str = "amendments";
pub const TICKET: &str = "ticket";
pub const NEW: &str = "new";
pub const STATUS: &str = "status";
pub const MCP: &str = "mcp";
pub const UI: &str = "ui";
pub const HOOK: &str = "hook";
pub const INSTALL: &str = "install";
pub const UNINSTALL: &str = "uninstall";
pub const CLAUDE_CODE: &str = "claude-code";
pub const GIT: &str = "git";

pub const ROOT: &str = "root";
pub const PATHS: &str = "paths";
pub const BASE: &str = "base";
pub const MAIN: &str = "main";
pub const TITLE: &str = "title";
pub const SCOPE: &str = "scope";
pub const GOAL: &str = "goal";
pub const DONE_WHEN: &str = "done-when";
pub const DECISIONS: &str = "decisions";
pub const AFTER: &str = "after";
pub const TICKET_ID: &str = "ticket-id";
pub const NEW_STATUS: &str = "new-status";
pub const REASON: &str = "reason";
pub const PORT: &str = "port";
pub const OWNER: &str = "owner";
pub const HARNESS: &str = "harness";
pub const FORGE: &str = "forge";
pub const DRY_RUN: &str = "dry-run";

const ID_SEPARATOR: char = ',';
const SPACE: char = ' ';

const TOP_LEVEL_ABOUT: &str = "soroe keeps a team's decisions aligned with what its agents do.";

const TOP_LEVEL_AFTER: &str = "\
Without `--root`, soroe reads the repository it runs in: the current directory or the
nearest one above it that holds an entry named `.git`, which soroe does not check, and
`GIT_DIR` and `GIT_WORK_TREE` are ignored. A directory with knowledge files but no
`.git` inside another working tree is refused: name the one you mean with `--root`.
`--root` names the root of the repository itself, not a directory inside it.

Exit codes: 0 when everything holds, 1 when a problem was found or a rule refused the
change, 2 when the command could not run: a usage error, a directory in no repository,
a path outside the repository, an unreadable or unwritable repository or unreadable
standard input. `hook claude-code` and `hook git` exit with 0 whatever happens, so that
they never block the agent or the commit. Each command says its own exit codes in its
`--help`.

Run `soroe help <command>` or `soroe <command> --help` for what a command does.";

const INIT_ABOUT: &str = "Set up the repository for soroe, writing only what is missing";
fn init_long() -> String {
    format!(
        "\
Set up the git repository it runs in for soroe: the folders of knowledge and tickets,
a first scope `cross-cutting` over every path when there is no scope yet, AGENTS.md,
and, for GitHub, the pull request template and the workflow .github/workflows/soroe.yml.
It installs the git hook in the `.git/hooks` of the clone, and leaves it out, naming the
directory, where the configuration of git sends the hooks elsewhere. It installs the
hook of Claude Code when the root holds `.claude` or `--harness claude-code` asks for it.
It first plans everything and checks every precondition, then writes. It never changes a
file that is there, and a second run writes nothing. It prints one line per item:
written, kept or left out, and why.

The forge is read from the URL of the `origin` remote. A scope needs an owner that soroe
cannot guess: give `--owner` when there is no scope yet. soroe never runs `git init`.
The git hook is local to each clone: every teammate runs `soroe init` or
`soroe hook install git` once.

Install soroe from a directory outside the repository with this line:
  {SOROE_INSTALL}
It builds soroe from its source with the Rust toolchain that soroe pins.
{UNTIL_A_RELEASE}
The workflow installs soroe too, on each run, at the commit that the soroe which wrote it
was built from. Change that commit in the workflow to move to another version.

Exit codes: 0 when the repository holds what init gives, also when it held it already,
1 when the knowledge already there has problems, which it prints, and nothing is
written, 2 when it could not run: not in a git repository, no `--owner` where a scope
must be written, something in the way of a file or folder, such as a symbolic link at
or on the way to it, a committed file that a sparse checkout leaves out, git missing from the PATH or a file that cannot be read or written."
    )
}

const CHECK_ABOUT: &str = "Check the knowledge files under docs/";
const CHECK_LONG: &str = "\
Check the knowledge files under docs/: decisions, scopes, gates and tickets, and the
links between them.

Exit codes: 0 when everything holds, 1 when a problem was found, 2 when the command
could not run.";

const GATES_ABOUT: &str = "List the gates and when each was last seen failing";
const GATES_LONG: &str = "\
List the gates and when each was last seen failing.

Exit codes: 0 when everything holds, 1 when a problem was found, 2 when the command
could not run.";

const BOARD_ABOUT: &str = "List the tickets by status";
const BOARD_LONG: &str = "\
List the tickets by status.

Exit codes: 0 when everything holds, 1 when a problem was found, 2 when the command
could not run.";

const CONTEXT_ABOUT: &str = "List the scopes of each path and the decisions in force there";
const CONTEXT_LONG: &str = "\
List the scopes each path belongs to and the decisions in force there. A path is read
from the current directory, or from the root when `--root` names it, and does not have
to exist. After `--` every word is a path.

Exit codes: 0 when it could answer, also for a path that belongs to no scope, 2 when it
could not run: a path outside the repository, or a directory in no repository.";

const INTENT_ABOUT: &str = "Check the intent record of a pull request description";
const INTENT_LONG: &str = "\
Check that a pull request description, read on standard input, carries the intent
record.

Exit codes: 0 when it does, 1 when a section is missing or empty, 2 when standard input
cannot be read.";

const AMENDMENTS_ABOUT: &str = "Check that every amended decision is dated, named and proven";
const AMENDMENTS_LONG: &str = "\
Check that each decision of the main branch whose `## Decision` section the working
tree changes, from the base revision and from the main branch, is dated in its
`amended` key, named under `## Decisions amended` in the pull request description, read
on standard input, and that its gates are proven again; and that no decision of the
main branch is gone.

Exit codes: 0 when everything holds, 1 when an amendment is not recorded, 2 when git
cannot read a revision or the command could not run.";

const TICKET_ABOUT: &str = "Write a ticket or change its status";
const TICKET_LONG: &str = "\
Write a ticket or change its status. Do not edit the front matter of a ticket by hand.

Exit codes: see `soroe ticket new --help` and `soroe ticket status --help`.";

const NEW_ABOUT: &str = "Write a new ticket with the next free number";
const NEW_LONG: &str = "\
Write a new ticket with the next free number. Each `--done-when` is one condition.
`<IDS>` are separated by commas, and the option can be repeated. It says which
repository the ticket was written into.

Exit codes: 0 when the ticket was written, 1 when a rule refused it, such as an unknown
scope or decision, 2 when the command could not run.";

const STATUS_ABOUT: &str = "Change the status of a ticket";
const STATUS_LONG: &str = "\
Change the status of a ticket. `abandoned` needs a `--reason`, which is kept under
`## Why abandoned`.

Exit codes: 0 when the status was changed, 1 when a rule refused the change, 2 when the
command could not run.";

const MCP_ABOUT: &str = "Serve the knowledge to agents over the Model Context Protocol";
const MCP_LONG: &str = "\
Serve the knowledge to agents over the Model Context Protocol, on standard input and
output, until standard input ends. A harness starts it as a child process.

Exit codes: 0 when standard input ends, 2 when it cannot write its answers.";

const UI_ABOUT: &str = "Serve a read-only page that shows the knowledge";
fn ui_long() -> String {
    format!(
        "\
Serve a read-only page that shows the knowledge, on 127.0.0.1 only, until it is
stopped. It prints its address. The port defaults to {}, and 0 asks the system for a
free one.

Exit codes: it runs until it is stopped, and exits with 2 when it cannot listen on its
port.",
        soroe_ui::DEFAULT_PORT
    )
}

const HOOK_ABOUT: &str = "Install, remove or run the hooks of harnesses and of git";
const HOOK_LONG: &str = "\
Install, remove or run the hooks of harnesses and of git. `hook install` and
`hook uninstall` change files of the repository. `hook claude-code` and `hook git` are
what Claude Code and git run, and they always exit with 0.

Exit codes: those of the command under it.";

const INSTALL_ABOUT: &str = "Install a hook";
const UNINSTALL_ABOUT: &str = "Remove a hook";
const UNINSTALL_LONG: &str = "\
Remove a hook. Only the hook of git can be removed. The hook of Claude Code is removed
from .claude/settings.json by hand.

Exit codes: see `soroe hook uninstall git --help`. `soroe hook uninstall claude-code`
changes nothing, says how to remove that hook and exits with 2.";
const UNINSTALL_CLAUDE_CODE_ABOUT: &str = "The hook of Claude Code is removed by hand";
pub const UNINSTALL_CLAUDE_CODE_REFUSAL: &str = "soroe cannot uninstall a hook for `claude-code`: only `git`, and the hook of `claude-code` is removed from .claude/settings.json by hand";
const INSTALL_LONG: &str = "\
Install a hook of Claude Code or of git.

Exit codes: see `soroe hook install claude-code --help` and
`soroe hook install git --help`.";

const INSTALL_CLAUDE_CODE_ABOUT: &str = "Add the hook of soroe to .claude/settings.json";
const INSTALL_CLAUDE_CODE_LONG: &str = "\
Add the hook of soroe to .claude/settings.json, the project settings of Claude Code,
and say what it wrote. The hook runs `soroe` from the PATH.

Exit codes: 0 when the settings hold the hook, 2 when it could not run on the settings
file: a root that is not a directory, a file that cannot be read or written, or one
that soroe cannot rewrite without changing it. No rule of soroe refuses anything there,
so it never exits with 1.";

const INSTALL_GIT_ABOUT: &str = "Install the git hook prepare-commit-msg";
const INSTALL_GIT_LONG: &str = "\
Install the git hook `prepare-commit-msg` that adds `Soroe-Session: <SOROE_SESSION>` to
the commit message when SOROE_SESSION is set. A hook already there is kept and runs
first. Say what was written and moved.

Exit codes: 0 when the hooks directory holds what was asked, also when it held it
already, 2 when it could not run: a root that is not in a git repository, git missing
from the PATH, a file that cannot be read or written, or a name that soroe would need
and that something else holds.";

const UNINSTALL_GIT_ABOUT: &str = "Remove the git hook and put back the one it kept";
const UNINSTALL_GIT_LONG: &str = "\
Remove the git hook that `hook install git` wrote, and put back the one it kept.

Exit codes: 0 when the hooks directory holds what was asked, also when it held it
already, 2 when it could not run: a root that is not in a git repository, git missing
from the PATH, a file that cannot be read or written, or a name that soroe would need
and that something else holds.";

const CLAUDE_CODE_HOOK_ABOUT: &str = "What Claude Code runs: the decisions in force for an edit";
const CLAUDE_CODE_HOOK_LONG: &str = "\
What Claude Code runs: reads the input of a hook on standard input and prints the
decisions in force for the edited file that this session was not given yet. At the
start of a session it names the session in SOROE_SESSION for the git hook.

This command reads no option. Every word after `hook claude-code` is ignored and named
on standard error, `--help` and `-h` included: after it, they are not help. Its help is
found with `soroe help hook claude-code` or `soroe hook help claude-code`.

Exit codes: always 0, whatever happens, so that it never blocks the agent.";

const GIT_HOOK_ABOUT: &str = "What the git hook runs";
const GIT_HOOK_LONG: &str = "\
What the git hook runs: `soroe hook git prepare-commit-msg <message file> [<source>
[<object>]]`. It adds the session trailer to the commit message.

This command reads no option. Every word after `hook git` is handed to the hook as git
gave it, and a word it does not use is ignored and named on standard error, `--help`
and `-h` included: after it, they are not help. Its help is found with
`soroe help hook git` or `soroe hook help git`.

Exit codes: always 0, whatever happens, so that it never blocks the commit.";

pub fn command() -> Node {
    choosing(
        Node::new(NAME)
            .bin_name(NAME)
            .version(soroe_core::VERSION)
            .about(TOP_LEVEL_ABOUT)
            .after_long_help(TOP_LEVEL_AFTER)
            .subcommand_required(true)
            .subcommand(init())
            .subcommand(rooted(CHECK, CHECK_ABOUT, CHECK_LONG))
            .subcommand(rooted(GATES, GATES_ABOUT, GATES_LONG))
            .subcommand(rooted(BOARD, BOARD_ABOUT, BOARD_LONG))
            .subcommand(context())
            .subcommand(intent())
            .subcommand(amendments())
            .subcommand(ticket())
            .subcommand(rooted(MCP, MCP_ABOUT, MCP_LONG))
            .subcommand(ui())
            .subcommand(hook()),
    )
}

fn rooted(name: &'static str, about: &'static str, long: &'static str) -> Node {
    Node::new(name).about(about).long_about(long).arg(root())
}

fn root() -> Arg {
    Arg::new(ROOT)
        .long(ROOT)
        .value_name("DIR")
        .allow_hyphen_values(true)
        .value_parser(value(directory))
        .help("The root of the repository, instead of the one found from here")
        .long_help(
            "The root of the repository, instead of the one found from the current directory.\n\
             It names the root itself, not a directory inside it.",
        )
}

fn init() -> Node {
    let harnesses: Vec<&str> = Harness::ALL.iter().map(|harness| harness.name()).collect();
    let forges: Vec<&str> = Forge::ALL.iter().map(|forge| forge.name()).collect();
    Node::new(INIT)
        .about(INIT_ABOUT)
        .long_about(init_long())
        .arg(
            Arg::new(OWNER)
                .long(OWNER)
                .value_name("LOGIN")
                .action(ArgAction::Append)
                .allow_hyphen_values(true)
                .value_parser(value(owner))
                .help("An owner of the first scope, as a forge login such as ana or a team such as acme/core. Repeat it for each owner. Needed only when there is no scope yet"),
        )
        .arg(
            Arg::new(HARNESS)
                .long(HARNESS)
                .value_name(harnesses.join("|"))
                .action(ArgAction::Append)
                .allow_hyphen_values(true)
                .value_parser(value(harness))
                .help("A harness whose hook to install even when the root shows no trace of it. Can be repeated"),
        )
        .arg(
            Arg::new(FORGE)
                .long(FORGE)
                .value_name(forges.join("|"))
                .allow_hyphen_values(true)
                .value_parser(value(forge))
                .help("The forge of the repository, instead of the one read from the `origin` remote"),
        )
        .arg(
            Arg::new(DRY_RUN)
                .long(DRY_RUN)
                .action(ArgAction::SetTrue)
                .help("Print the plan and write nothing"),
        )
        .arg(root())
}

fn context() -> Node {
    Node::new(CONTEXT)
        .about(CONTEXT_ABOUT)
        .long_about(CONTEXT_LONG)
        .arg(
            Arg::new(PATHS)
                .value_name("PATH")
                .num_args(1..)
                .required(true)
                .help("A file or directory to list the scopes and decisions of"),
        )
        .arg(root())
}

fn intent() -> Node {
    Node::new(INTENT)
        .about(INTENT_ABOUT)
        .long_about(INTENT_LONG)
}

fn amendments() -> Node {
    Node::new(AMENDMENTS)
        .about(AMENDMENTS_ABOUT)
        .long_about(AMENDMENTS_LONG)
        .arg(
            Arg::new(BASE)
                .long(BASE)
                .value_name("REVISION")
                .required(true)
                .allow_hyphen_values(true)
                .value_parser(value(revision))
                .help("The tip of the branch the pull request targets, or a commit id"),
        )
        .arg(
            Arg::new(MAIN)
                .long(MAIN)
                .value_name("REVISION")
                .required(true)
                .allow_hyphen_values(true)
                .value_parser(value(revision))
                .help("The main branch, such as origin/main"),
        )
        .arg(root())
}

fn ticket() -> Node {
    choosing(
        Node::new(TICKET)
            .about(TICKET_ABOUT)
            .long_about(TICKET_LONG)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommand(new_ticket())
            .subcommand(ticket_status()),
    )
}

fn new_ticket() -> Node {
    Node::new(NEW)
        .about(NEW_ABOUT)
        .long_about(NEW_LONG)
        .arg(
            Arg::new(TITLE)
                .long(TITLE)
                .value_name("TEXT")
                .required(true)
                .allow_hyphen_values(true)
                .value_parser(value(text_line))
                .help("The title of the ticket, on one line"),
        )
        .arg(
            Arg::new(SCOPE)
                .long(SCOPE)
                .value_name("SCOPE_ID")
                .required(true)
                .allow_hyphen_values(true)
                .value_parser(value(scope_id))
                .help("The scope the ticket belongs to"),
        )
        .arg(
            Arg::new(GOAL)
                .long(GOAL)
                .value_name("TEXT")
                .required(true)
                .allow_hyphen_values(true)
                .value_parser(value(text_line))
                .help("The goal of the ticket, on one line"),
        )
        .arg(
            Arg::new(DONE_WHEN)
                .long(DONE_WHEN)
                .value_name("TEXT")
                .required(true)
                .action(ArgAction::Append)
                .allow_hyphen_values(true)
                .value_parser(value(text_line))
                .help("One condition for the ticket to be done. Repeat it for each condition"),
        )
        .arg(
            Arg::new(DECISIONS)
                .long(DECISIONS)
                .value_name("IDS")
                .action(ArgAction::Append)
                .allow_hyphen_values(true)
                .value_parser(value(decision_ids))
                .help("Decisions the ticket applies, such as D-0009,D-0029. Can be repeated"),
        )
        .arg(
            Arg::new(AFTER)
                .long(AFTER)
                .value_name("IDS")
                .action(ArgAction::Append)
                .allow_hyphen_values(true)
                .value_parser(value(ticket_ids))
                .help("Tickets that come first, such as T-0008,T-0007. Can be repeated"),
        )
        .arg(root())
}

fn ticket_status() -> Node {
    Node::new(STATUS)
        .about(STATUS_ABOUT)
        .long_about(STATUS_LONG)
        .arg(
            Arg::new(TICKET_ID)
                .value_name("TICKET_ID")
                .required(true)
                .value_parser(ticket_id)
                .help("The ticket to change, such as T-0009"),
        )
        .arg(
            Arg::new(NEW_STATUS)
                .value_name(status_names())
                .required(true)
                .value_parser(ticket_status_word)
                .help(format!("The new status: {}", TicketStatus::choices())),
        )
        .arg(
            Arg::new(REASON)
                .long(REASON)
                .value_name("TEXT")
                .allow_hyphen_values(true)
                .value_parser(value(text_line))
                .help("Why the ticket is abandoned, on one line. `abandoned` needs it"),
        )
        .arg(root())
}

fn ui() -> Node {
    Node::new(UI)
        .about(UI_ABOUT)
        .long_about(ui_long())
        .arg(
            Arg::new(PORT)
                .long(PORT)
                .value_name("NUMBER")
                .allow_hyphen_values(true)
                .value_parser(value(port_number))
                .help(format!(
                    "The port to listen on, from 0 to 65535. Defaults to {}, and 0 asks the system for a free one",
                    soroe_ui::DEFAULT_PORT
                )),
        )
        .arg(root())
}

fn hook() -> Node {
    choosing(
        Node::new(HOOK)
            .about(HOOK_ABOUT)
            .long_about(HOOK_LONG)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommand(choosing(
                Node::new(INSTALL)
                    .about(INSTALL_ABOUT)
                    .long_about(INSTALL_LONG)
                    .subcommand_required(true)
                    .arg_required_else_help(true)
                    .subcommand(rooted(
                        CLAUDE_CODE,
                        INSTALL_CLAUDE_CODE_ABOUT,
                        INSTALL_CLAUDE_CODE_LONG,
                    ))
                    .subcommand(rooted(GIT, INSTALL_GIT_ABOUT, INSTALL_GIT_LONG)),
            ))
            .subcommand(choosing(
                Node::new(UNINSTALL)
                    .about(UNINSTALL_ABOUT)
                    .long_about(UNINSTALL_LONG)
                    .subcommand_required(true)
                    .arg_required_else_help(true)
                    .subcommand(rooted(GIT, UNINSTALL_GIT_ABOUT, UNINSTALL_GIT_LONG))
                    .subcommand(
                        Node::new(CLAUDE_CODE)
                            .about(UNINSTALL_CLAUDE_CODE_ABOUT)
                            .hide(true),
                    ),
            ))
            .subcommand(
                Node::new(CLAUDE_CODE)
                    .about(CLAUDE_CODE_HOOK_ABOUT)
                    .long_about(CLAUDE_CODE_HOOK_LONG),
            )
            .subcommand(
                Node::new(GIT)
                    .about(GIT_HOOK_ABOUT)
                    .long_about(GIT_HOOK_LONG),
            ),
    )
}

#[derive(Clone)]
struct Value<T>(fn(&str) -> Result<T, String>);

fn value<T>(parse: fn(&str) -> Result<T, String>) -> Value<T> {
    Value(parse)
}

fn option_names(node: &Node) -> Vec<String> {
    node.get_arguments()
        .filter(|argument| argument.get_id() != "help" && argument.get_id() != "version")
        .filter_map(|argument| argument.get_long())
        .map(|name| format!("--{name}"))
        .collect()
}

impl<T: Send + Sync + Clone + 'static> TypedValueParser for Value<T> {
    type Value = T;

    fn parse_ref(
        &self,
        node: &Node,
        argument: Option<&Arg>,
        text: &OsStr,
    ) -> Result<T, clap::Error> {
        let options = option_names(node);
        let parse = self.0;
        let checked = move |word: &str| -> Result<T, String> {
            if options.iter().any(|option| option == word) {
                Err(format!("`{word}` is the name of an option, not a value"))
            } else {
                parse(word)
            }
        };
        checked.parse_ref(node, argument, text)
    }
}

fn choosing(node: Node) -> Node {
    let names: Vec<&str> = node
        .get_subcommands()
        .filter(|child| !child.is_hide_set())
        .map(Node::get_name)
        .collect();
    let joined = names.join("|");
    node.subcommand_value_name(joined)
}

fn directory(text: &str) -> Result<PathBuf, String> {
    Ok(PathBuf::from(text))
}

fn revision(text: &str) -> Result<Revision, String> {
    Revision::parse(text).ok_or_else(|| {
        format!("a revision that git can read, such as `origin/main` or a commit id, in one word; `{text}` is not one")
    })
}

fn port_number(text: &str) -> Result<u16, String> {
    let is_digits = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    is_digits
        .then(|| text.parse::<u16>().ok())
        .flatten()
        .ok_or_else(|| {
            format!("`{text}` is not a port: write a number from 0 to 65535, where 0 asks the system for a free one")
        })
}

fn owner(text: &str) -> Result<Owner, String> {
    Owner::try_from(text).map_err(|refusal| refusal.to_string())
}

fn harness(text: &str) -> Result<Harness, String> {
    Harness::parse(text).ok_or_else(|| {
        let names: Vec<&str> = Harness::ALL.iter().map(|harness| harness.name()).collect();
        format!(
            "`{text}` is not a harness soroe has a hook for: write {}",
            names.join(" or ")
        )
    })
}

fn forge(text: &str) -> Result<Forge, String> {
    Forge::parse(text).map_err(|refusal| refusal.to_string())
}

fn text_line(text: &str) -> Result<TextLine, String> {
    TextLine::from_str(text).map_err(|refusal| refusal.to_string())
}

fn scope_id(text: &str) -> Result<ScopeId, String> {
    ScopeId::from_str(text).map_err(|refusal| refusal.to_string())
}

fn decision_id(text: &str) -> Result<DecisionId, String> {
    DecisionId::from_str(text).map_err(|refusal| refusal.to_string())
}

fn ticket_id(text: &str) -> Result<TicketId, String> {
    TicketId::from_str(text).map_err(|refusal| refusal.to_string())
}

fn status_names() -> String {
    let names: Vec<String> = TicketStatus::IN_BOARD_ORDER
        .iter()
        .map(ToString::to_string)
        .collect();
    names.join("|")
}

fn ticket_status_word(text: &str) -> Result<TicketStatus, String> {
    TicketStatus::from_str(text).map_err(|refusal| refusal.to_string())
}

fn decision_ids(text: &str) -> Result<Vec<DecisionId>, String> {
    ids(text, decision_id)
}

fn ticket_ids(text: &str) -> Result<Vec<TicketId>, String> {
    ids(text, ticket_id)
}

fn ids<T>(text: &str, parse: fn(&str) -> Result<T, String>) -> Result<Vec<T>, String> {
    let pieces: Vec<&str> = text.split(ID_SEPARATOR).collect();
    let last = pieces.len().saturating_sub(1);
    pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| {
            let after_a_comma = if index > 0 {
                piece.trim_start_matches(SPACE)
            } else {
                piece
            };
            let before_a_comma = if index < last {
                after_a_comma.trim_end_matches(SPACE)
            } else {
                after_a_comma
            };
            parse(before_a_comma)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_node(node: &Node) -> Vec<&Node> {
        let mut nodes = vec![node];
        for child in node.get_subcommands() {
            nodes.extend(every_node(child));
        }
        nodes
    }

    fn every_path<'a>(node: &'a Node, prefix: &[String]) -> Vec<(Vec<String>, &'a Node)> {
        let mut found = vec![(prefix.to_vec(), node)];
        for child in node.get_subcommands() {
            let mut path = prefix.to_vec();
            path.push(child.get_name().to_string());
            found.extend(every_path(child, &path));
        }
        found
    }

    #[test]
    fn no_option_of_a_command_is_taken_as_the_value_of_another_option_of_it() {
        let tree = command();
        let mut tried = 0;
        for (path, node) in every_path(&tree, &[]) {
            let names = option_names(node);
            let taking_a_value = node.get_arguments().filter(|argument| {
                argument.get_long().is_some() && argument.get_action().takes_values()
            });
            for argument in taking_a_value {
                let option = format!("--{}", argument.get_long().unwrap_or_default());
                for name in &names {
                    let mut line = vec![NAME.to_string()];
                    line.extend(path.clone());
                    line.extend([option.clone(), name.clone()]);
                    let refused = command().try_get_matches_from(&line);
                    let message = refused.err().map(|error| error.to_string());
                    let expected = format!("`{name}` is the name of an option, not a value");
                    assert!(
                        message
                            .as_deref()
                            .is_some_and(|text| text.contains(&expected)),
                        "{line:?}: {message:?}"
                    );
                    tried += 1;
                }
            }
        }
        assert!(tried > 40, "{tried}");
    }

    #[test]
    fn the_commands_that_list_their_subcommands_name_them_in_their_usage() {
        let tree = command();
        for (path, node) in every_path(&tree, &[]) {
            let visible: Vec<&str> = node
                .get_subcommands()
                .filter(|child| !child.is_hide_set())
                .map(Node::get_name)
                .collect();
            if visible.is_empty() {
                continue;
            }
            let mut line = vec![NAME.to_string()];
            line.extend(path.clone());
            line.push("no-such-command".to_string());
            let error = command().try_get_matches_from(&line).err();
            let message = error.map(|error| error.to_string()).unwrap_or_default();
            assert!(
                message.contains(&format!("<{}>", visible.join("|")))
                    || message.contains(&format!("[{}]", visible.join("|"))),
                "{line:?}: {message}"
            );
        }
    }

    #[test]
    fn every_command_says_its_exit_codes() {
        let mut tree = command();
        tree.build();
        for (path, node) in every_path(&tree, &[]) {
            if path.iter().any(|name| name == "help") || node.is_hide_set() {
                continue;
            }
            let long = node.clone().render_long_help().to_string();
            assert!(
                long.contains("Exit codes:"),
                "{path:?} does not say its exit codes: {long}"
            );
        }
    }

    #[test]
    fn the_command_tree_is_consistent() {
        command().debug_assert();
    }

    #[test]
    fn every_command_and_argument_has_help() {
        let mut tree = command();
        tree.build();
        for node in every_node(&tree) {
            assert!(
                node.get_about().is_some(),
                "`{}` has no about",
                node.get_name()
            );
            for argument in node.get_arguments() {
                assert!(
                    argument.get_help().is_some() || argument.get_long_help().is_some(),
                    "`{}` of `{}` has no help",
                    argument.get_id(),
                    node.get_name()
                );
            }
        }
    }

    #[test]
    fn the_commands_that_read_no_root_do_not_take_one() {
        let tree = command();
        let takes_a_root = |node: &Node| node.get_arguments().any(|a| a.get_id() == ROOT);
        let find = |path: &[&str]| {
            path.iter()
                .try_fold(&tree, |node, name| node.find_subcommand(name))
        };
        for path in [&[INTENT][..], &[HOOK, CLAUDE_CODE], &[HOOK, GIT]] {
            let node = find(path);
            assert!(node.is_some_and(|node| !takes_a_root(node)), "{path:?}");
        }
        for path in [
            &[INIT][..],
            &[CHECK],
            &[GATES],
            &[BOARD],
            &[CONTEXT],
            &[AMENDMENTS],
            &[TICKET, NEW],
            &[TICKET, STATUS],
            &[MCP],
            &[UI],
            &[HOOK, INSTALL, CLAUDE_CODE],
            &[HOOK, INSTALL, GIT],
            &[HOOK, UNINSTALL, GIT],
        ] {
            let node = find(path);
            assert!(node.is_some_and(takes_a_root), "{path:?}");
        }
    }
}
