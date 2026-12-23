# Documentation map

This directory holds two kinds of files, and they do not have the same weight.

| Kind | Where | Weight |
| --- | --- | --- |
| Knowledge | [`decisions/`](decisions), [`scopes/`](scopes), [`gates/`](gates) | It rules. soroe reads it and checks it |
| Tickets | [`tickets/`](tickets) | The work to do. soroe reads them, checks them and writes them |
| Explanation | The other `.md` files here | It explains. It restates decisions in prose and adds what is not decided yet |

## Which source rules

When two sources disagree, the first one in this list wins, and the other one is a bug to fix.

1. A gate. What CI refuses is refused, whatever a text says.
2. An `accepted` decision, then a `proposed` one. A `replaced` or `rejected` decision rules on nothing.
3. [`AGENTS.md`](../AGENTS.md), which is a summary of the decisions for harnesses.
4. The explanations in this directory.
5. Anything outside the repository: a conversation, a ticket, a document, an agent's memory. It does not exist for soroe until it is a file here.

## Where to find what

| File | Answers |
| --- | --- |
| [thesis.md](thesis.md) | What problem soroe solves, and for whom |
| [architecture.md](architecture.md) | How it is built: the core, the storage in git, the surfaces |
| [roadmap.md](roadmap.md) | In what order, and what has to be validated first |
| [positioning.md](positioning.md) | What exists already, and where soroe differs |
| [glossary.md](glossary.md) | What each term means |
| [open-questions.md](open-questions.md) | What is not decided |
| [decisions/](decisions) | What is decided, one file each |
| [scopes/](scopes) | Who has authority over what |
| [gates/](gates) | Which checks enforce the decisions, and the proof that each one can fail |
| [tickets/](tickets) | What is to be done next, one file each |

## How knowledge changes

1. Anyone, person or agent, proposes a decision as a new file with `status: proposed`. An agent that worked something out by itself sets `origin: inferred`.
2. An owner of the scope rules. Merging the pull request that sets `status: accepted` is the validation. So is merging one that sets `rejected`.
3. When the rule on a subject changes, the decision that holds it is amended in place and keeps its id ([D-0042](decisions/D-0042-a-decision-is-amended-in-place.md)). A pull request never holds two decisions on the same subject. Only when a subject splits or merges does a new decision list the old one under `replaces`, and the old one takes the status `replaced` in the same pull request.
4. An open question that gets an answer becomes a decision and leaves [open-questions.md](open-questions.md).
5. A decision that can be checked gets a gate. The gate is registered in [`gates/`](gates) once it has been seen failing on a known violation.

## Knowledge file format, version 0

A knowledge file is Markdown that opens with front matter. The format is deliberately narrow: a file that a lenient parser would half-read is refused here, because a rule that silently fails to load is the failure soroe exists to prevent. See [D-0017](decisions/D-0017-knowledge-files-are-markdown-with-strict-front-matter.md).

```markdown
---
id: D-0042
title: "Storage: one repository per level of confidentiality"
status: proposed
scope: cross-cutting
origin: stated
date: 2026-12-20
replaces: [D-0007]
---

# D-0042: Storage: one repository per level of confidentiality
```

- The file starts with a `---` line, and a second `---` line closes the front matter.
- Between them, every line is `key: value` with one space after the colon. No blank line, no indentation, no comment, no key twice.
- A key is made of lowercase letters, digits and hyphens, and starts with a letter.
- A value is plain text, text in double quotes, or a list on one line: `[a, b, "c, d"]`.
- Plain text must be quoted when it holds `: `, ` #` or a comma, when it ends with a colon, or when it starts with a character that YAML reserves.
- Quoted text cannot hold `"` or `\`.
- A key that the kind of file does not define is an error. So is a missing required key.

A link between two items is declared on one side only, so that it cannot contradict itself: a gate lists the decisions it `enforces`, a decision lists the ones it `replaces`, a scope names the one it `inherits` from.

The knowledge directories and the tickets directory hold those files and nothing else, not even a `README.md`. A file whose name starts with a dot, such as `.DS_Store` or `.gitkeep`, is not read and is no problem. Their documentation is this file.

### Decisions

A decision is a choice that binds the people and the agents working in its scope. One file per decision, named `D-0000-short-title.md`. The number is never reused.

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | `D-` and four digits, the same as in the file name |
| `title` | yes | The decision in a few words |
| `status` | yes | `proposed`, `accepted`, `replaced` or `rejected` |
| `scope` | yes | The id of a scope |
| `origin` | yes | `stated` by a person, `observed` in practice, or `inferred` by an agent |
| `date` | yes | The day it was written, as `YYYY-MM-DD` |
| `replaces` | no | List of the decision ids this one supersedes, when a subject was split or merged |

The body has three sections: `## Decision`, `## Why` and `## Check`. The last one names the gate that enforces the decision, or says plainly that nothing does yet.

| Status | Meaning |
| --- | --- |
| `proposed` | Applied for now, waiting for an owner of the scope to rule. Anyone, person or agent, may propose |
| `accepted` | An owner of the scope validated it |
| `replaced` | A later decision lists it under `replaces`, and is accepted or was itself replaced by one that leads to an accepted decision, because its subject was split or merged. The file stays, so that its id still leads somewhere |
| `rejected` | Ruled out, and no other decision covers its subject. The file stays, so that nobody proposes it again without new facts |

### Scopes

A scope says where knowledge applies and who has authority over it. One file per scope, named `<id>.md`. A scope is referred to by its name, so the name is the id and there is no number.

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | The file name without `.md` |
| `title` | yes | A short name |
| `owners` | yes | List of forge logins who validate knowledge in this scope. At least one |
| `paths` | yes | List of path patterns, relative to the repository root, where the scope applies. At least one. Their syntax is below |
| `inherits` | no | The id of the scope it inherits from |

A path pattern is small on purpose, and soroe refuses one it cannot read ([D-0035](decisions/D-0035-scope-paths-use-a-small-pattern-syntax.md), proposed).

- A pattern is segments separated by `/`, relative to the repository root.
- A segment without `*` matches a segment with exactly the same name. Matching is case sensitive.
- `*` inside a segment stands for any characters, none included, and never for a `/`. `docs/*.md` matches `docs/README.md`, not `docs/decisions/D-0001-a.md`.
- A segment that is exactly `**` stands for any number of segments, none included. `**/Cargo.toml` matches `Cargo.toml` and `crates/soroe-cli/Cargo.toml`, `crates/**/tests` matches `crates/tests`, and `docs/**` matches `docs` and everything under it. `**` alone matches every path.
- Nothing else is allowed. `soroe check` refuses a pattern that is empty, starts or ends with `/`, has an empty segment, a `.` or a `..` segment, a segment that starts or ends with whitespace, starts with `!`, holds `?`, `[`, `]`, `{`, `}` or `\`, or has `**` inside a longer segment. For everything under a directory, write `docs/**`, not `docs/`.

These patterns are not those of `.github/CODEOWNERS` or `.gitignore`. There, `*.rs` matches at any depth and a leading `/` anchors a pattern to the root. Here, every pattern starts at the root, so `*.rs` matches only the files at the root, and `**/*.rs` matches them all.

The scopes of a path are every scope with a pattern that matches it, then the scopes they inherit from, each once. A scope comes before the scope it inherits from. Scopes are ordered by the length of their chain of `inherits`, the longest first, and scopes with chains of the same length are in id order, so a narrow scope with no parent can come after a broad one. Under each scope, the decisions in force, `proposed` or `accepted`, come in the order of their ids. A path that no pattern matches belongs to no scope, and nothing is in force for it through a scope.

The owners listed in a scope and the entries of `.github/CODEOWNERS` say the same thing in two places. Nothing checks that they agree yet, so change them together.

### Gates

A gate is a deterministic check that enforces one or more decisions. One file per gate, named `<id>.md`. The id is also the name of the CI step that runs the gate.

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | The file name without `.md` |
| `title` | yes | What the gate guarantees, in a few words |
| `enforces` | yes | List of decision ids. At least one, and none of them replaced or rejected |
| `command` | yes | The command that runs the gate from the repository root |
| `proven` | yes | The date the gate was last seen failing on a known violation, as `YYYY-MM-DD`, or `never` |

The body has two sections: `## What it checks` and `## Proof`. The proof says which violation was injected and what the gate answered.

To add a gate:

1. Write the check and add it as a step of `.github/workflows/gates.yml`. The step name is the gate id and its `run` line is the gate's `command`. A test refuses any difference.
2. Inject a violation and watch the gate fail. A gate that has only ever passed proves nothing ([D-0005](decisions/D-0005-a-gate-is-proven-by-a-failure.md)).
3. Record the date in `proven` and describe the violation under `## Proof`.

### Tickets

A ticket is a piece of work to do. One file per ticket, named `T-0000-short-title.md`. Two tickets never share a number. See [D-0012](decisions/D-0012-knowledge-in-files-journal-on-git-refs.md).

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | `T-` and four digits, the same as in the file name |
| `title` | yes | The work in a few words |
| `status` | yes | `todo`, `in-progress`, `needs-human`, `done` or `abandoned` |
| `scope` | yes | The id of a scope |
| `date` | yes | The day it was written, as `YYYY-MM-DD` |
| `decisions` | no | List of the decision ids the work relies on or carries out |
| `after` | no | List of the ticket ids that must be done first |

The body has two sections: `## Goal` and `## Done when`. An abandoned ticket adds `## Why abandoned`, so that the discarded option and its reason are kept. Each of these sections holds some text: `soroe check` reports one that is missing or empty.

The status changes in the same pull request as the work. `needs-human` means that an agent cannot go further without a person's ruling.

soroe writes tickets, so that an agent never edits their front matter itself. A person can still edit a ticket by hand.

```sh
cargo run --package soroe-cli -- ticket new --title "Choose a licence" --scope cross-cutting \
  --goal "Pick the licence of the project." \
  --done-when "A licence file is at the root." --done-when "The choice is a decision." \
  --decisions D-0001,D-0014 --after T-0001
cargo run --package soroe-cli -- ticket status T-0002 abandoned --reason "Settled by T-0007."
```

- `ticket new` takes the number after the highest ticket number present, so a gap is never filled. The number of a ticket whose file was deleted is taken again when no higher number is present. It writes `docs/tickets/T-0000-short-title.md`, where the short title is the title in lowercase ASCII words joined by hyphens and cut between two words at 50 characters. A first word longer than 50 characters is cut at 50. A letter outside ASCII, such as `é`, separates words like a space does, so `Café résumé` gives `caf-r-sum`. The title is kept whole in the front matter. The ticket starts as `todo`, dated today. Each `--done-when` is one bullet under `## Done when`. A decision or a ticket named twice in `--decisions` or `--after` is written once, where it first appears. Before anything is written, the new ticket is checked with the integrity rules: its scope, its decisions and the tickets it comes after must exist.
- The goal, each condition and each reason is one line of text. One that starts with `#` is refused, because the file would read it as a Markdown heading and lose the section it belongs to. So is one that starts with a code fence, three backticks or three tildes, or that holds `<!--`: the file would read what follows as code or as a comment, and the sections after it would be lost.
- Today is the day in UTC, read from the system clock. The standard library has no time zone database, so a ticket written late in the evening west of Greenwich, or early in the morning east of it, carries the UTC date.
- `ticket status` rewrites the `status` line and nothing else, so every other byte of the file, its line endings included, stays as it was. `abandoned` needs `--reason`, and the reason is added under `## Why abandoned`, at the end of the file when the section does not exist yet. A reason that is already a line of that section is not added again, and when the ticket is already abandoned nothing is written. An abandoned ticket stays abandoned: to take the work up again, open a new ticket ([D-0032](decisions/D-0032-an-abandoned-ticket-stays-abandoned.md), proposed). Setting the status a ticket already has writes nothing.
- Several soroe processes may write tickets at the same time, for instance agents that share one working tree. Each `ticket new` and `ticket status`, and each call of `open_ticket` and `change_ticket_status`, reads the tickets, decides and writes while it alone holds a lock of the operating system, which the system releases when the process ends, also when it dies. So two writers never take one number, and an abandoned ticket stays abandoned whatever runs beside it. `check`, `gates`, `board`, `context` and the tools that read share the same lock while they read the tickets, so they never see a file half written. A ticket file is created in place and never over an existing file, and `ticket status` writes the file in place, so its permissions and a symbolic link are kept. Nothing but ticket files is added to the repository. Waiting for the lock lasts at most 5 seconds: then the command fails with exit code 2, or the tool with an error, and says to try again. On Unix the lock is taken on the directory `docs/tickets` itself, and this was tested on Linux only. Elsewhere it is a file in the temporary directory of the system, which is not tested. An editor or `git` takes no lock, so a reader can still meet a file they are writing. A writer killed while it writes a ticket can leave the file empty or cut short: `soroe check` reports it, and nothing is written until the file is put right: for a status change on a tracked ticket, restore it with `git checkout -- <file>`; for a new ticket, whose empty file is not tracked, delete it ([D-0038](decisions/D-0038-the-mcp-server-writes-tickets-through-the-core.md), proposed).
- `--decisions` and `--after` take ids separated by commas. Spaces next to a comma are dropped, and nothing else: `" D-0009"` is not a decision id.
- Both commands write only into knowledge that holds together: when `soroe check` would report a problem, they print it and write nothing ([D-0033](decisions/D-0033-soroe-writes-only-into-knowledge-that-holds-together.md), proposed).

## Checking

```sh
cargo run --package soroe-cli -- check   # every problem, as path:line: message
cargo run --package soroe-cli -- gates   # the gate registry and its proofs
cargo run --package soroe-cli -- board   # the tickets, by status
cargo run --package soroe-cli -- context <path> [<path> ...]   # the scopes of each path and the decisions in force there
cargo run --package soroe-cli -- intent   # reads a pull request description on standard input
cargo run --package soroe-cli -- ticket new --title <text> --scope <id> --goal <text> --done-when <text>
cargo run --package soroe-cli -- ticket status <ticket id> <status> [--reason <text>]
cargo run --package soroe-cli -- mcp   # serves the knowledge to agents, see below
cargo run --package soroe-cli -- ui    # shows the knowledge in a local page, see below
cargo run --package soroe-cli -- hook install claude-code [--root <dir>]   # adds the hook of soroe to Claude Code, see below
cargo run --package soroe-cli -- hook claude-code   # what Claude Code runs, see below
```

### Help and usage errors

The command line is read with `clap` ([D-0044](decisions/D-0044-the-command-line-is-parsed-with-clap.md), proposed). `soroe --help` lists the commands, one line each, and explains how the root is found and what the exit codes mean. Every command and subcommand answers `--help` and `-h` on standard output with exit code 0 and says what it does, except the one that Claude Code runs, `hook claude-code`: it reads no option, so a `--help`, `-h` or `--` after it is a word like any other, ignored and named on standard error, and it delivers and exits with 0 as without it. Its help is `soroe help hook claude-code` or `soroe hook help claude-code`, and `soroe hook --help` lists it. Each command says its exit codes in its help; `ticket`, `hook` and `hook install` point to the commands under them. `soroe help <command>` shows what `soroe <command> --help` shows, also for a subcommand such as `soroe help ticket new`. `soroe` with no argument prints the same as `soroe --help`. `soroe --version` and `-V` print the name and the version. A mistyped command or option is refused with exit code 2 and a suggestion, such as `a similar subcommand exists: 'check'`. A usage error is printed on standard error with exit code 2. It starts with `error:` and, for an unknown subcommand, ends with the usage of the command, which lists the valid subcommands, as in `Usage: soroe ticket <new|status>`. A missing argument or an unknown option is followed by the usage line, and a value that is refused, such as `--port -1` or an unknown status, by a hint to try `--help`, without a usage line. A command that needs a subcommand and gets none, `ticket`, `hook` and `hook install`, prints its help on standard error and exits with 2. A value that begins with `-` is a value, unless it is the name of one of the options of the command. A path given to `context` that begins with one `-`, such as `-x.rs` or `-5`, is a path, wherever it stands among the options, except `-h`, which is help. A word that begins with `--` is an option, unless it comes after a `--`, which ends the options, so every word after it is a path. `--root=<dir>` is read like `--root <dir>`. An argument that is not UTF-8 is refused with exit code 2, except when the first word is `hook`, where the refusal is printed and the exit code is 0, so that the hooks never block.

### Finding the repository

Every command that reads or writes the repository finds its root from the directory it runs in, so it can run from any subdirectory ([D-0043](decisions/D-0043-the-root-is-the-nearest-working-tree-of-git.md), proposed). The root is the current directory or the nearest directory above it that holds an entry named `.git`, a directory or a file, so a linked worktree and a submodule are roots of their own, and so is a repository nested inside another, even without knowledge. The search stops at a directory where git keeps a repository, such as a bare repository or a `.git` directory, and does not go up into a directory that `GIT_CEILING_DIRECTORIES` names, absolute paths separated as in `PATH`. soroe does not run git for this, so it finds its root also when git is not on the `PATH`. It differs from git in three ways: it does not check that the `.git` it finds is a repository, so an empty `.git` file or a `.git` directory that is no repository stops the walk there, where git fails or goes on to the parent; it reads neither `GIT_DIR` nor `GIT_WORK_TREE`; and it reads paths as UTF-8, so a directory name that is not UTF-8 makes a relative path given to `context` refused with exit code 2, instead of read as another path. A directory that holds `docs/decisions` or `docs/scopes` but no `.git`, inside a working tree whose top is another directory, is refused with exit code 2 by every command that reads or writes, the install of hooks included: the message names both directories and gives `--root` with each, so a change is never sent silently to the outer repository. The hook of Claude Code delivers nothing for a file in such a directory, and exits with 0. When no working tree holds the current directory, the command says so, names a directory above that holds `docs/decisions` or `docs/scopes` when there is one, writes nothing and exits with 2. Inside a `.git` directory or a bare repository it does the same, since there is no working tree to read.

`--root <dir>` names the root itself, and every command but `intent` and the one that Claude Code runs takes it. It is read as given, from any directory, and also when it is in no git repository, so a directory that holds the knowledge files can be read without git. A directory below the top of a working tree that holds neither `docs/decisions` nor `docs/scopes` is refused with exit code 2 and a message that names the root to give instead. A path that does not exist, or that is not a directory, is refused with exit code 2 and a message that says which. `--root` given twice is a usage error.

A path given to `context` is read from the current directory, as git reads one, or from the root when `--root` names it: from `crates/soroe-core/src`, `domain/day.rs` is `crates/soroe-core/src/domain/day.rs` and `../../../docs/README.md` is `docs/README.md`. An absolute path inside the root is read too, through a symbolic link to the root as well. The answer names each path from the root.

`check` exits with 0 when the knowledge holds together, 1 when it found problems, and 2 when it could not run, for instance because the repository cannot be read. `gates` and `board` exit with 0 when they list what they read, 1 when the knowledge has problems, which they print instead of the list, and 2 when they could not run. `context` takes paths as said above. A path does not have to exist, so an agent can ask before it creates a file. `./` and empty segments are dropped and `..` is resolved without looking at the disk. An empty path names nothing, from any directory. For each path, it prints the scopes it belongs to and, under each scope, the decisions in force with their id, status and title, or says that the path belongs to no scope. It exits with 0 when it could answer, also for a path that belongs to no scope, 1 when the knowledge has problems, which it prints instead of an answer, and 2 when it could not run: a usage error, a directory in no repository, a path that is not a path in the repository because it is absolute and outside the root, holds `\`, names nothing, leaves the repository through `..` or has a name that is not UTF-8 on its way, or a repository that cannot be read. `intent` reads a pull request description on standard input and checks that it carries the five sections of the intent record. It exits with 0 when the record is complete, 1 when a section is missing or empty, and 2 when it could not run: a usage error, or standard input that cannot be read, such as text that is not valid UTF-8. `ticket new` and `ticket status` print the absolute path of the file they wrote, so a person sees which repository it went to. They exit with 0 when the ticket is written, or already had the status asked for, 1 when a rule refused the change or the knowledge has problems, with nothing written, and 2 when they could not run: a usage error, such as an unknown status, or a repository that cannot be read or written. `hook install claude-code` exits with 0 when the settings hold the hook, also when they held it already, and 2 when it could not run on the settings file: a root that is not a directory, a file that cannot be read or written, or one that soroe cannot rewrite without changing it. No rule of soroe refuses anything there, so it never exits with 1. `hook claude-code` always exits with 0. Every other command exits with 2 on a usage error.

## Serving agents over MCP

`soroe mcp [--root <dir>]` is a server of the Model Context Protocol on standard input and output. A harness starts it as a child process and talks to it: there is no server to keep running, and nothing to start by hand. To register it, give the harness the command `soroe` with the arguments `mcp` and, when the harness starts it in a directory outside the repository, `--root <dir>`. Started anywhere inside the repository, it finds the root as the other commands do, once when it starts. During development, the command is `cargo` with the arguments `run --quiet --locked --package soroe-cli -- mcp --root <dir>`. Where a harness keeps this setting, and in which syntax, is in its own documentation.

The server reads one JSON-RPC message per line and writes one answer per line. Nothing but protocol messages goes to standard output, and diagnostics, such as a line that is not JSON, go to standard error. A line that cannot be read gets the JSON-RPC parse error, and the server goes on. When standard input ends, the server exits with 0. It exits with 2 when it can no longer write its answers.

It serves the protocol revision `2026-07-28`, which carries its version in the `_meta` of every request and needs no handshake, and the revisions `2025-11-25` and `2025-06-18`, which open with `initialize` ([D-0037](decisions/D-0037-the-mcp-server-is-dual-era-and-serves-the-read-side-as-tools.md), proposed). It offers tools and nothing else. Each tool reads the knowledge again when it is called, so an answer is never older than the files. Four tools read and two write, through the same use cases and with the same refusals as `soroe ticket new` and `soroe ticket status` ([D-0038](decisions/D-0038-the-mcp-server-writes-tickets-through-the-core.md), proposed).

| Tool | Arguments | Answers |
| --- | --- | --- |
| `context_of_paths` | `paths`: a list of paths relative to the repository root | The scopes of each path and the decisions in force there, as `soroe context` does |
| `read_decision` | `id`: a decision id, such as `D-0009` | The decision in full: status, scope, origin, date, the decisions it replaces, and the text of its sections `Decision`, `Why` and `Check` |
| `list_tickets` | `status`, optional: one of the statuses of a ticket | The tickets, grouped by status in the order of `soroe board` |
| `check_knowledge` | none | What `soroe check` says: the counts and what has no gate, or every problem as `path:line: message` |
| `open_ticket` | `title`, `scope`, `goal` and `done_when`, a list of at least one condition, all required. `decisions` and `after`, optional lists of ids | Writes a ticket with the next number and the status `todo`, as `soroe ticket new` does, and says its id and path |
| `change_ticket_status` | `ticket`: a ticket id. `status`: one of the statuses. `reason`, optional, needed by `abandoned` and refused with any other status | Changes the status as `soroe ticket status` does, and says whether it wrote anything |

`open_ticket` and `change_ticket_status` are not read-only. Their annotations say so: neither reaches outside the repository, `open_ticket` only adds a file and is not idempotent, and `change_ticket_status` replaces the status that was there and is idempotent. When a rule refuses, the result is an error that names the rule with the sentence the command line prints, such as an `abandoned` without a reason, a reason with another status, leaving `abandoned`, an unknown ticket, scope or decision, a line that starts with `#`, or knowledge with problems, and nothing is written. An argument of the wrong type, a missing one, an id that is badly formed or an unknown status is an error that says what is accepted. `soroe mcp` always offers the two tools that write, and its `instructions` tell an agent to open and move tickets with them and never by editing files. The schema of each tool says what it accepts as far as JSON Schema can, and never refuses what the tool accepts: one line of text, a goal, condition or reason that does not start with `#` or a code fence and holds no `<!--`, a title with an ASCII letter or digit, and a `reason` with `abandoned` only.

Each answer is text written for an agent, with the same content as structured JSON beside it. When the knowledge has problems, when a decision does not exist, when an argument is wrong or a path leaves the repository, the tool answers with a result marked as an error and a message that says what to do, so that the agent can correct itself. A request that names no known tool, or that the server cannot read as a call, gets a JSON-RPC error.

## Showing the knowledge in a local page

`soroe ui [--root <dir>] [--port <number>]` serves a page that shows the knowledge of the repository in a browser, and prints its address, such as `http://127.0.0.1:7313/`, as one line on standard output. It serves until it is stopped, for instance with Ctrl+C. The port is 7313 unless `--port` names another, and `--port 0` asks the system for a free one. It exits with 2 when it cannot listen on the port, for instance because another program holds it.

| Address | Shows |
| --- | --- |
| `/` | The board: the tickets in columns by status, in the order of `soroe board`, each with its id, title and scope |
| `/tickets/<id>` | One ticket: its status, scope and date, the decisions it relies on, the tickets it comes after, its goal, its conditions and, when abandoned, its reasons |
| `/decisions` | Every decision with its id, title, status, scope and the gates that enforce it. A decision in force that no gate enforces is marked "No gate" |
| `/decisions/<id>` | One decision: its status, scope, origin, date, gates, what it replaces and what replaces it, and the text of its three sections |
| `/gates` | Every gate with its command, the decisions it enforces and the day it was last seen failing. A gate never seen failing is marked "Never proven" |
| `/scopes` | Every scope with its owners, its path patterns, the scope it inherits from and the decisions in force in it |
| `/problems` | What `soroe check` finds, as `path:line: message` |

Each id is a link to the page or the line that shows it. Every request reads the knowledge again, so a page is never older than the files. When the knowledge has problems, every page says so at the top and shows what could be read, which may be incomplete.

The page is local and read-only ([D-0039](decisions/D-0039-the-first-interface-is-a-read-only-local-page.md), proposed). It listens on `127.0.0.1` only, and no option changes that. It answers `GET` and `HEAD`. Another method in capital letters, such as `POST`, gets `405`, and a request line that it cannot read, such as one whose method is not made of capital letters only, like `get`, or whose target does not start with `/`, like `OPTIONS *`, gets `400`. It writes nothing to the repository.

Any website open in a browser on the same machine can send a request to the page, but the browser does not let that website read the answer. A page on another port of the same host is `same-site` for the browser, so its request is served; it still cannot read the answer. The page answers only a request addressed to `127.0.0.1` or `localhost` with its own port, and gets `421` otherwise, so that a website cannot read the answers through DNS rebinding either. A browser marks a request that another website makes with `Sec-Fetch-Site: cross-site`, and the page answers it with `403`, also when you follow a link to the page from another website. Reloading repeats the refusal: type the address, or open it from a bookmark. Every answer carries `Cross-Origin-Resource-Policy: same-origin`, so that a browser refuses to load it into a page of another website, as an image for instance.

A client has 5 seconds from the moment its connection is accepted to send its request head, however slowly it sends the bytes. Then the connection is closed, with `408` when part of a head arrived. The answer must be taken within 10 seconds. Besides the time to read the knowledge and to build the page, a connection lasts at most about 16 seconds. At most 32 connections are served at once, and a connection beyond them is closed at once. Each connection is let go after its deadline, but a program on the same machine that keeps reconnecting can keep the 32 slots busy. This is a local page for one person, and that limit is accepted.

It uses no script and fetches nothing from elsewhere. The navigation sits on the left and collapses with the button at its top. On a narrow screen it becomes a bar at the top, which opens with a button in the same place. Without a script the page does not remember the choice: every page starts with the navigation open on a wide screen and closed on a narrow one. Light and dark follow the setting of the system.

## Pushing decisions into Claude Code

`soroe hook install claude-code [--root <dir>]` adds the hook of soroe to `.claude/settings.json`, the project settings of Claude Code that a team commits. From then on, when the agent edits or writes a file in a session, Claude Code runs `soroe hook claude-code`, and soroe hands the agent the decisions in force for that file that the session has not been given yet ([D-0040](decisions/D-0040-claude-code-hooks-push-the-decisions-in-force-once-per-session.md), proposed). The facts about Claude Code that this relies on are cited under "Sources" below.

This repository does not install the hook yet, because `soroe` is not on anyone's `PATH` until the binary can be installed. Installing it here is the next step once it can.

### The install

The install writes two entries and prints them with the file:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "hooks": [
          {
            "args": [
              "hook",
              "claude-code"
            ],
            "command": "soroe",
            "timeout": 10,
            "type": "command"
          }
        ],
        "matcher": "Edit|Write"
      }
    ],
    "SessionStart": [
      {
        "hooks": [
          {
            "args": [
              "hook",
              "claude-code"
            ],
            "command": "soroe",
            "timeout": 10,
            "type": "command"
          }
        ],
        "matcher": "compact|clear"
      }
    ]
  }
}
```

- Both entries are command hooks in exec form: `"command": "soroe"` with `"args": ["hook", "claude-code"]`. Claude Code resolves the command as an executable on the `PATH` and starts it without a shell ("Exec form and shell form"). Everyone who works in the repository with Claude Code needs `soroe` on their `PATH`: without it, each edit shows a `hook failed` notice, and the edit still goes ahead. Each entry has a `timeout` of 10 seconds, where the default is 600 ("Timeouts"). `onFailure` is not set.
- `PostToolUse` has the matcher `Edit|Write`, an exact list of tool names ("Matcher patterns"). The input of `Write` and `Edit` carries `tool_input.file_path`, always absolute ("PreToolUse input"). `NotebookEdit` is left out: neither the documentation of hooks nor the section "NotebookEdit tool behavior" of `https://code.claude.com/docs/en/tools-reference.md` documents the field that holds its path.
- `SessionStart` has the matcher `compact|clear`, the sources that fire after a compaction and after `/clear` ("SessionStart").
- Without `--root`, the file goes to the root found from the current directory, as said in "Finding the repository". A root named with `--root` must be an existing directory, or nothing is written and the command exits with 2. A root that is not a git checkout with `docs/decisions` or `docs/scopes` still gets the file, and the command says that the hook stays silent there until the repository has knowledge.
- The file is created when it is absent. Otherwise every other key and every other hook is kept. Under `PostToolUse` and `SessionStart` only, an earlier entry of soroe is replaced. It is recognised as a handler whose program is `soroe` or `soroe.exe`, with or without a directory before it, with the arguments `hook claude-code`, either in exec form or as the first words of a shell command such as `/usr/local/bin/soroe hook claude-code`. An entry of soroe under any other event is someone's choice and is kept. When the two entries are already there and no other entry of soroe is under those two events, nothing is written and the command says so.
- A file that soroe cannot rewrite without changing it is left as it is, with the reason and the exit code 2, which is the exit code of a command that could not run: no rule of soroe refuses anything here, so the install never exits with 1. That is a file that begins with a UTF-8 byte order mark, which JSON does not allow, one that is not a JSON object, one whose `hooks` is not an object of lists of matcher groups whose `hooks` are lists of objects, and one that holds a number whose value would change once read and written again, such as an integer beyond 64 bits that would become a floating-point number, or a number beyond the range of a 64-bit floating-point number, such as `1e400`, which is valid JSON. The message says that the number would not be written back with the same value and names the key that holds it. A number out of range is reported first, even when the file has another fault after it.
- A file that is written again has its keys in alphabetical order and an indentation of two spaces, and the command says so: `serde_json` keeps no key order without its feature `preserve_order`, which [D-0036](decisions/D-0036-json-is-read-and-written-with-serde-json-in-surface-crates.md) does not allow. `serde_json::Value` also keeps one value per key, so a key written twice keeps only its last value, and soroe cannot see that to refuse it.
- The file is replaced whole, never written in place: soroe writes a temporary file in the same directory, flushes it to the disk, gives it the permissions of the file it replaces and renames it over that file, so a crash leaves the old file or the new one. When `.claude/settings.json` is a symbolic link, the file it points to is replaced and the link is kept. When a step fails, the temporary file is removed. A process that is killed while it writes leaves its temporary file behind, named `.settings.json.soroe-<process id>-<n>.tmp`, in the directory of the file it replaces, usually `.claude`, to be deleted by hand.

### What the agent receives

After an edit or a write, the hook reads the input of the hook on standard input. On `PostToolUse`, and on `PreToolUse` should someone register it there, it takes `session_id`, `agent_id` when there is one, and `tool_input.file_path`, finds the repository of the file, and asks the core which decisions are in force for that path and which of them the recipient has not been given yet. It prints them as one JSON object, `hookSpecificOutput` with `hookEventName` and `additionalContext`, which Claude Code puts in a system reminder next to the tool result ("Add context for Claude", "PostToolUse decision control"). When nothing is new it prints nothing.

- For each new decision, the text gives its id, status, scope and title, says which decisions proposed and not yet ruled on would replace it, as a fact, and quotes its `## Decision` section line by line with `> `, narrowest scope first, in the order of `soroe context`. The text is written as statements about the repository, as the documentation advises: imperative out-of-band wording can trigger the prompt-injection defences of the agent ("Add context for Claude").
- The text stays within 9,000 UTF-16 code units, below the 10,000 characters at which Claude Code caps `additionalContext` ("JSON output"). The size of a delivery is a product choice of the owner who asked for D-0040. A delivery shows in full as many decisions as fit, filling the budget in the order of the context and skipping a text that does not fit to try the next ones. Whether a text can ever fit depends on the decision alone: its text is measured with the longest header a delivery can have, which holds a path of 500 characters that each take two code units, and with the largest notes about decisions listed earlier and coming later, so a decision that fits on one edit fits on every edit where it comes first, whatever the path or what was given before. A decision whose text can never fit is shown by its id, title and where to read it, `docs/decisions/<id>-*.md`, `soroe context <path>` and the MCP tool `read_decision`. A decision that could fit but does not fit this time is announced for later, never shown by reference. The decisions in force that did not fit this time are announced as coming with the next edit, by id and title while they fit and otherwise by their number, and the next edit of a file they govern delivers the next batch in full. So over a few edits the agent receives every decision in full.
- A decision whose text was shown in full counts as given, and so does one shown by its id, title and where to read it. A decision announced as coming does not count as given, so nothing that was not shown is ever counted as given. Nothing is counted as given before the output was written to standard output: when the write fails, as with a pipe whose reader is gone, or when the hook is cancelled before that, nothing is recorded. A standard output that was closed before soroe started counts as written, because the Rust runtime opens `/dev/null` in its place and the write succeeds there. Claude Code always reads the hook through a pipe.
- Each decision comes once per session, agent and repository, and again when its title, its status or its rule changed since it was given, so that an agent does not go on with a rule that was amended. A subagent, which has a context of its own, gets the decisions itself, apart from the main agent of the session. A later file in another scope brings only the decisions not listed yet, and an edit that brings nothing new prints nothing. The input carries `agent_id` when the hook fires inside a subagent or an in-process teammate ("Common input fields"). An `agent_id` is kept under the same rule as a session id (see "Where the memory lives").
- Two repositories are remembered apart, since each numbers its decisions from D-0001. The repository is found from the directory of the file as the command line finds it from the current one: the nearest directory that holds `.git`, a directory or a file, without passing a directory where git keeps a repository or going up into one that `GIT_CEILING_DIRECTORIES` names. It is a repository of soroe when it holds `docs/decisions` or `docs/scopes`, and it is told apart from the others by its canonical path. Otherwise the hook stays silent, also for a file inside a repository of soroe that belongs to a nested checkout without knowledge, and for a path inside a `.git` directory.
- After a compaction or `/clear`, the main agent of the session forgets what it was given in every repository, so the next edit brings the decisions again: compaction summarises the context that hooks added with the rest of the conversation (section "What survives compaction" of `https://code.claude.com/docs/en/context-window.md`). What subagents were given is kept, since their context is their own. Resuming a session does not make soroe forget, because on resume Claude Code replays the text that a `PostToolUse` hook added rather than running the hook again ("Add context for Claude").
- When the knowledge has problems or cannot be read, the agent is told so once per recipient and repository, with the first problems, and again after the knowledge has answered once, instead of hearing nothing: a silent hook would read as "no decision applies here". Nothing is delivered until the knowledge holds together again, since soroe asserts nothing from knowledge that does not hold together ([D-0033](decisions/D-0033-soroe-writes-only-into-knowledge-that-holds-together.md)).
- Control characters other than newlines and tabs, such as ESC or BEL, are replaced with U+FFFD before the text is measured. A `<system-reminder` or `</system-reminder` in a text, in any case of letters, has its `<` written `&lt;`, which is also what Claude Code does ("Add context for Claude"), so a decision cannot close the reminder that carries it. `serde_json` writes the JSON, so no text can break it.
- Titles are cut at 300 characters and the path at 500 in the text, so that one decision always fits. Composing a delivery takes time in proportion to the number of decisions.

### How it is built

The use cases `brief_on_edit` and `forget_deliveries` of the application know nothing of Claude Code. Its input, output, settings and event names live in the module `claude_code` of the crate `soroe-hooks`, beside which another harness can be added. The wording of a delivery, in that crate, does the arithmetic of the budget and returns which decision it showed in which form. What counts as given is a rule of the domain, `Form::counts_as_given`, and `DeliveryRecord` updates itself from what was shown.

### Where the memory lives

What each agent of a session was given in each repository is kept in a disposable file outside the repository, never in something that git shows. soroe never keeps it in a directory that other users can write, so it never uses the temporary directory of the system by default. The directory is the first of these that applies:

1. The directory that the variable `SOROE_SESSION_MEMORY` names, when it is set and not empty. It is the choice of its user and overrides everything below.
2. `soroe/sessions` under `XDG_RUNTIME_DIR`, when that variable is an absolute path.
3. `soroe/sessions` under `XDG_STATE_HOME`, when that variable is an absolute path.
4. `.local/state/soroe/sessions` under `HOME`, when that variable is an absolute path.

On Windows, the second to fourth places are replaced by one: `soroe\sessions` under `LOCALAPPDATA`, when that variable is an absolute path. This was never run on Windows: it was only compiled for it.

When none of them applies, for instance when no variable among them is set or each is empty or relative, there is no memory: every edit delivers the decisions in force again, standard error says why, and the hook still exits with 0. A compaction or `/clear` then has nothing to forget.

- Inside the directory, each session has a directory named by its id, and each recipient and repository a file: `main.<hash>.delivered` for the main agent and `agent-<agent id>.<hash>.delivered` for a subagent.
- `<hash>` is the 128-bit FNV-1a hash of the bytes of the canonical path of the repository, in 32 hexadecimal digits. FNV-1a is a fixed, published function, so its output does not change with the version of Rust, which the hasher of the standard library does not promise. It is not a cryptographic hash and two paths could share one, so the file also holds the path of its repository, and a file whose path is another one is read as an empty record: a shared hash can cost a repeated delivery, never a missed one.
- A name is at most 177 bytes long and holds only ASCII letters, digits, `-`, `_` and `.`, so it cannot leave its directory. A session id or agent id is kept only when it has 1 to 128 ASCII letters, digits, `-` or `_`, so it can never name another path. For any other id the decisions are delivered on every edit.
- On Unix, soroe creates every directory of the memory that is missing so that only its owner can open it, with the mode `0700`, including `.local` and `.local/state` under `HOME` and the directory a variable names, and every file so that only its owner can read it, with the mode `0600`. A directory that already exists keeps its mode.
- On Unix, in one of the default places, soroe uses the directories `soroe` and `sessions`, and in every place the directory of a session, only when each is a real directory, not a symbolic link, that others cannot open and that the user soroe runs as owns, and that is still the same directory, by device and inode, once its owner is known. The directory that a variable names, and its parents, are not checked: they belong to the user who set the variable.
- To tell which user soroe runs as without a library beyond the standard one, soroe reads the owner of `/proc/self` on Linux, which creates nothing. Where that cannot be read, as on macOS, it creates a new file inside the directory it checks, reads the owner of that file, which is always the user soroe runs as, and removes it, also when reading the owner fails. Once known, the user is kept for the rest of the run, so this happens at most once per run that succeeds.
- On Unix, a record is never reached through a symbolic link, also one that points nowhere, and is never anything but a regular file with a single name. soroe creates a record only where no name exists yet, and opens an existing one only after it has seen that the name is a regular file, without creating it and without emptying it; before it reads, empties or writes anything, it checks that the file it opened is the one the name designates, that it has no second name, a hard link, and that the user soroe runs as owns it.
- Forgetting after a compaction or `/clear` checks the same directories in the same way as an edit does, through the same function, and empties only records that pass the same checks. A directory that does not exist yet is nothing to forget, and forgetting creates none.
- When a check refuses a directory or a record, the memory is unavailable for that edit: the decisions are delivered without being remembered, and standard error says why.
- What remains. The checks hold against other users of the machine, not against the same user or root: another process of the same user, or root, can still swap a name between a check and its use. A directory named by `SOROE_SESSION_MEMORY` under a parent that others can write, such as a directory of `/tmp`, can be replaced by another user before soroe creates it, and where `/proc/self` cannot be read the file that tells the owner is created through a path in it, which such a user could send elsewhere and leave behind: the checks on the directory of each session and on each record still refuse what they find there, but only a parent that others cannot write closes those gaps. On another system than Unix, soroe refuses only a directory or a record that is not a real directory or a regular file, and checks neither owner nor permissions.
- Claude Code runs the hooks that match an event in parallel ("Hook handler fields"), and `PostToolUse` fires once per tool, concurrently when Claude makes parallel tool calls ("PostToolBatch"). So each hook holds an exclusive lock of the operating system on the file of its recipient and repository while it reads, decides, writes its output and keeps the record, and gives up after 2 seconds.
- Losing the memory only costs a repeated delivery: a file that cannot be read as a record is an empty record, and when the memory cannot be held or written, or the input has no usable session id or agent id, the decisions are delivered without being remembered.
- soroe never deletes or prunes the files. They are a few hundred bytes each. The system empties `XDG_RUNTIME_DIR` when the user's last session ends. Under `XDG_STATE_HOME`, `~/.local/state` or a directory named by `SOROE_SESSION_MEMORY` they stay until a person deletes them: removing the directory `soroe/sessions`, or the one the variable names, at any time when no hook is running only costs repeated deliveries.

### The hook never blocks

The hook never blocks the agent. It exits with 0 whatever happens: malformed input, a file outside every repository of soroe, knowledge that cannot be read, a memory that cannot be written, a standard output that cannot be written, an argument it does not know, even an internal panic, which it catches. What went wrong goes to standard error, which Claude Code shows in its debug log only and which Claude never sees from a hook that exits with 0 ("Exit code 0"). By construction a `PostToolUse` hook cannot stop the edit, which has already happened ("Exit code 2 behavior per event"). Without `onFailure`, a hook that fails or times out is a non-blocking error ("Block the action when a hook fails"). That field needs Claude Code v2.1.295 or later and is not set here.

### Known limits

- Edits made through `Bash` are not seen: "Claude Code doesn't run a `PostToolUse` hook matching `Edit|Write` when a `Bash` command or a process outside Claude Code rewrites the same file" ("PostToolUse"). The documentation describes `tool_response.bashEditDiff`, but as a best-effort list in public beta, recorded only in some modes, and it is not used.
- Notebooks edited with `NotebookEdit` are not seen, because the documentation does not describe the field that holds their path.
- Two conditions decide whether Claude Code runs the hook at all. First, workspace trust: in an interactive session, "Claude Code holds back hooks from every settings file, including your own `~/.claude/settings.json`, until you accept the workspace trust dialog for the folder, or for a parent directory whose trust extends to it". A `-p` or SDK session "never shows the dialog and treats the folder as trusted" ("Workspace trust"). Until the folder is trusted, the hook does not run at all. Second, the primary working directory: "Claude Code reads the shared `.claude/settings.json` from the session's primary working directory, so to use a file committed at the repository root, start Claude Code there" (section "Keep personal settings out of a repository" of `https://code.claude.com/docs/en/settings.md`). A session started in a subdirectory of the repository does not run the hook installed at its root.
- A teammate without `soroe` on the `PATH` gets a hook that fails to start on every edit. The documentation calls that a non-blocking error: "your hook exits with any other code, or fails in some other way, such as failing to start or printing invalid JSON. The action proceeds unless the hook is one whose failure blocks the action" ("Exit code output"). The edit goes ahead, with a `hook failed` notice. This is why the hook is not installed in this repository yet.
- A fork starts a session that holds the earlier conversation ("SessionStart"). If its id is new, the decisions are delivered once more. `/rewind` with a summary, or any other way of removing turns without a `SessionStart`, is not seen, and what was delivered in the removed turns is not delivered again.
- Repository hooks do not run in some hosted sessions: "in a cloud thread in a project, none of a repository's `.claude/settings.json` permission rules, hooks, or `env` apply", and a session with several repositories in an Anthropic-hosted environment reads only `enabledPlugins` and `extraKnownMarketplaces` from each repository's file (section "Settings in cloud sessions" of `https://code.claude.com/docs/en/settings.md`).
- A decision whose text alone can never fit is given as a title with where to read it, and counts as given: the agent has its id and where to read it, but not its text.
- Subagents compact on their own: "Compaction triggers as the subagent's own context approaches the auto-compact window" (section "Auto-compaction" of `https://code.claude.com/docs/en/sub-agents.md`), and an in-process teammate follows the auto-compact window of its definition (section "Use subagent definitions for teammates" of `https://code.claude.com/docs/en/agent-teams.md`). soroe forgets only on `SessionStart`, so a subagent or a teammate whose context was compacted is not given the decisions again.
- A change to the `## Why` or the `## Check` section of a decision alone does not bring it again to a recipient that was given it.
- Any problem in the knowledge stops every delivery in that repository, and is reported once, until the knowledge holds together again.
- A symbolic link inside a repository that points into another repository is resolved by its text, not by its target: the file gets the decisions of the repository the link sits in.
- An edit that `soroe` cannot finish within the 10 seconds of its timeout is cancelled by Claude Code and delivers nothing; the next edit tries again. Reading the knowledge can wait up to 5 seconds for a writer of tickets ([D-0038](decisions/D-0038-the-mcp-server-writes-tickets-through-the-core.md)), and the memory up to 2.
- The hook and the install were never run on Windows.
- Nothing checks the documentation of Claude Code again when it changes: the facts under "Sources" are to be read again before relying on them.

### Sources

The facts about Claude Code were read on 2026-12-21 in its documentation of hooks, `https://code.claude.com/docs/en/hooks.md`, unless another page is named. The sections cited are "Hook locations" (the project settings that can be committed and shared with the team), "Exec form and shell form", "Timeouts", "Matcher patterns", "PreToolUse input", "SessionStart", "Common input fields", "Add context for Claude", "PostToolUse decision control", "JSON output", "Hook handler fields", "PostToolBatch", "Exit code 0", "Exit code output", "Exit code 2 behavior per event", "Block the action when a hook fails", "PostToolUse" and "Workspace trust". The other pages are `https://code.claude.com/docs/en/tools-reference.md`, section "NotebookEdit tool behavior", `https://code.claude.com/docs/en/context-window.md`, section "What survives compaction", `https://code.claude.com/docs/en/sub-agents.md`, section "Auto-compaction", `https://code.claude.com/docs/en/agent-teams.md`, section "Use subagent definitions for teammates", and `https://code.claude.com/docs/en/settings.md`, sections "Keep personal settings out of a repository" and "Settings in cloud sessions". The documentation names no minimum version of Claude Code for the fields used here. The one exception is `onFailure`, which needs v2.1.295 or later and is not set.

## What is not built yet

The journal, threads, candidates and their promotion queue, delivery to harnesses beyond the MCP server and the hook of Claude Code, the delivery canary and the desktop application are described in [architecture.md](architecture.md) and do not exist yet. Until they do, a pull request plays the part of the promotion queue and its description carries the intent record ([D-0021](decisions/D-0021-every-pull-request-carries-an-intent-record.md)), which the gate `intent-record` checks.
