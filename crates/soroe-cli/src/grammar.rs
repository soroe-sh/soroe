use std::ffi::OsStr;
use std::path::PathBuf;

use clap::builder::TypedValueParser;
use clap::{Arg, Command as Node};

pub const NAME: &str = "soroe";
pub const CHECK: &str = "check";
pub const GATES: &str = "gates";
pub const BOARD: &str = "board";
pub const INTENT: &str = "intent";

pub const ROOT: &str = "root";

const TOP_LEVEL_ABOUT: &str = "soroe keeps a team's decisions aligned with what its agents do.";

const TOP_LEVEL_AFTER: &str = "\
Without `--root`, soroe reads the repository it runs in: the current directory or the
nearest one above it that holds an entry named `.git`, which soroe does not check, and
`GIT_DIR` and `GIT_WORK_TREE` are ignored. A directory with knowledge files but no
`.git` inside another working tree is refused: name the one you mean with `--root`.
`--root` names the root of the repository itself, not a directory inside it.

Exit codes: 0 when everything holds, 1 when a problem was found, 2 when the command
could not run: a usage error, a directory in no repository, an unreadable repository or
unreadable standard input. Each command says its own exit codes in its `--help`.

Run `soroe help <command>` or `soroe <command> --help` for what a command does.";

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

const INTENT_ABOUT: &str = "Check the intent record of a pull request description";
const INTENT_LONG: &str = "\
Check that a pull request description, read on standard input, carries the intent
record.

Exit codes: 0 when it does, 1 when a section is missing or empty, 2 when standard input
cannot be read.";

pub fn command() -> Node {
    choosing(
        Node::new(NAME)
            .bin_name(NAME)
            .version(soroe_core::VERSION)
            .about(TOP_LEVEL_ABOUT)
            .after_long_help(TOP_LEVEL_AFTER)
            .subcommand_required(true)
            .subcommand(rooted(CHECK, CHECK_ABOUT, CHECK_LONG))
            .subcommand(rooted(GATES, GATES_ABOUT, GATES_LONG))
            .subcommand(rooted(BOARD, BOARD_ABOUT, BOARD_LONG))
            .subcommand(intent()),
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

fn intent() -> Node {
    Node::new(INTENT)
        .about(INTENT_ABOUT)
        .long_about(INTENT_LONG)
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
        assert!(tried > 2, "{tried}");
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
        let node = find(&[INTENT]);
        assert!(node.is_some_and(|node| !takes_a_root(node)), "{INTENT}");
        for path in [&[CHECK][..], &[GATES], &[BOARD]] {
            let node = find(path);
            assert!(node.is_some_and(takes_a_root), "{path:?}");
        }
    }
}
