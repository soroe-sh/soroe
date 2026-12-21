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
3. A decision is never edited to say something else. A new decision lists the old one under `replaces`, and the old one takes the status `replaced` in the same pull request.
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

The knowledge directories and the tickets directory hold those files and nothing else, not even a `README.md`. Their documentation is this file.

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
| `replaces` | no | List of the decision ids this one supersedes |

The body has three sections: `## Decision`, `## Why` and `## Check`. The last one names the gate that enforces the decision, or says plainly that nothing does yet.

| Status | Meaning |
| --- | --- |
| `proposed` | Applied for now, waiting for an owner of the scope to rule. Anyone, person or agent, may propose |
| `accepted` | An owner of the scope validated it |
| `replaced` | A later accepted decision lists it under `replaces`. The file stays, so the history reads without the tool |
| `rejected` | Ruled out. The file stays, so that nobody proposes it again without new facts |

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

A ticket is a piece of work to do. One file per ticket, named `T-0000-short-title.md`. Two tickets never share a number. See [D-0029](decisions/D-0029-tickets-are-markdown-files-that-soroe-reads-and-writes.md).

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
- The goal, each condition and each reason is one line of text. One that starts with `#` is refused, because the file would read it as a Markdown heading and lose the section it belongs to.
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

`check` exits with 0 when the knowledge holds together, 1 when it found problems, and 2 when it could not run, for instance because the repository cannot be read. `gates` and `board` exit with 0 when they list what they read, 1 when the knowledge has problems, which they print instead of the list, and 2 when they could not run. `context` takes paths relative to the repository root, such as `crates/soroe-core/src/lib.rs`. A path does not have to exist, so an agent can ask before it creates a file. `./` and empty segments are dropped and `..` is resolved without looking at the disk. For each path, it prints the scopes it belongs to and, under each scope, the decisions in force with their id, status and title, or says that the path belongs to no scope. It exits with 0 when it could answer, also for a path that belongs to no scope, 1 when the knowledge has problems, which it prints instead of an answer, and 2 when it could not run: a usage error, a path that is not a path in the repository because it is absolute, holds `\`, names nothing or leaves the repository through `..`, or a repository that cannot be read. `intent` reads a pull request description on standard input and checks that it carries the five sections of the intent record. It exits with 0 when the record is complete, 1 when a section is missing or empty, and 2 when it could not run: a usage error, or standard input that cannot be read, such as text that is not valid UTF-8. `ticket new` and `ticket status` exit with 0 when the ticket is written, or already had the status asked for, 1 when a rule refused the change or the knowledge has problems, with nothing written, and 2 when they could not run: a usage error, such as an unknown status, or a repository that cannot be read or written. `hook install claude-code` exits with 0 when the settings hold the hook, also when they held it already, and 2 when it could not run on the settings file: a root that is not a directory, a file that cannot be read or written, or one that soroe cannot rewrite without changing it. No rule of soroe refuses anything there, so it never exits with 1. `hook claude-code` always exits with 0. Every other command exits with 2 on a usage error.

## Serving agents over MCP

`soroe mcp [--root <dir>]` is a server of the Model Context Protocol on standard input and output. A harness starts it as a child process and talks to it: there is no server to keep running, and nothing to start by hand. To register it, give the harness the command `soroe` with the arguments `mcp` and, when the harness does not start it at the root of the repository, `--root <dir>`. During development, the command is `cargo` with the arguments `run --quiet --locked --package soroe-cli -- mcp --root <dir>`. Where a harness keeps this setting, and in which syntax, is in its own documentation.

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

`open_ticket` and `change_ticket_status` are not read-only. Their annotations say so: neither reaches outside the repository, `open_ticket` only adds a file and is not idempotent, and `change_ticket_status` replaces the status that was there and is idempotent. When a rule refuses, the result is an error that names the rule with the sentence the command line prints, such as an `abandoned` without a reason, a reason with another status, leaving `abandoned`, an unknown ticket, scope or decision, a line that starts with `#`, or knowledge with problems, and nothing is written. An argument of the wrong type, a missing one, an id that is badly formed or an unknown status is an error that says what is accepted. `soroe mcp` always offers the two tools that write, and its `instructions` tell an agent to open and move tickets with them and never by editing files. The schema of each tool says what it accepts as far as JSON Schema can, and never refuses what the tool accepts: one line of text, a goal, condition or reason that does not start with `#`, a title with an ASCII letter or digit, and a `reason` with `abandoned` only.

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

`soroe hook install claude-code [--root <dir>]` adds the hook of soroe to `.claude/settings.json`, the project settings of Claude Code that a team commits. From then on, when the agent edits or writes a file in a session, Claude Code runs `soroe hook claude-code`, and soroe hands the agent the decisions in force for that file that the session has not been given yet ([D-0040](decisions/D-0040-claude-code-hooks-push-the-decisions-in-force-once-per-session.md), proposed). The facts about Claude Code it relies on were read on 2026-12-21 in its documentation of hooks, `https://code.claude.com/docs/en/hooks.md`, and the decision cites each one.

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

- Claude Code starts `soroe` from the `PATH`, with no shell. Everyone who works in the repository with Claude Code needs `soroe` on their `PATH`: without it, each edit shows a hook error, and the edit still goes ahead.
- The root must be an existing directory, or nothing is written and the command exits with 2. A root that is not a git checkout with `docs/decisions` or `docs/scopes` still gets the file, and the command says that the hook stays silent there until the repository has knowledge.
- The file is created when it is absent. Otherwise every other key and every other hook is kept, an older entry of soroe under `PostToolUse` or `SessionStart` is replaced, also one written as a shell command with a path such as `/usr/local/bin/soroe hook claude-code`, and an entry of soroe under another event is kept. When the two entries are already there, nothing is written and the command says so. A file is left as it is, with the reason and the exit code 2, when it begins with a byte order mark, is not valid JSON, has a `hooks` that is not an object of lists of matcher groups, or holds a number that would not be written back with the same value, such as an integer beyond 64 bits, whose key is named. A file that is written again has its keys in alphabetical order and an indentation of two spaces, because soroe does not keep the order of keys of a JSON object, and the command says so. A key written twice keeps only its last value, and soroe cannot see that to refuse it.
- The file is replaced whole: soroe writes a temporary file beside it, flushes it to the disk and renames it over the old one, with the permissions of the old one, so a crash leaves the old file or the new one. When `.claude/settings.json` is a symbolic link, the file it points to is replaced.
- After an edit or a write, the hook lists for each new decision its id, status, scope and title, says which decisions proposed and not yet ruled on would replace it, and quotes its `## Decision` section, narrowest scope first. Each decision comes once per session and agent: a subagent, which has a context of its own, gets the decisions itself, a later file in another scope brings only the decisions not listed yet, and an edit that brings nothing new prints nothing. Two repositories are remembered apart, since each numbers its decisions from D-0001.
- The text stays under 9,000 characters, below the 10,000 that Claude Code accepts. It shows in full as many decisions as fit, in order, skipping a text that does not fit for the next ones. A decision whose text alone can never fit is named with where to read it. The others are announced as coming with the next edit and are not counted as given, so a few edits bring every decision in full. Nothing is counted as given before the text was written to standard output. Control characters other than newlines and tabs are replaced.
- After a compaction or `/clear`, the main agent of the session forgets what it was given in every repository, so the next edit brings the decisions again. Resuming a session does not, because Claude Code replays the text it was given.
- When the knowledge has problems or cannot be read, the agent is told so once, with the first problems, instead of hearing nothing, and nothing is delivered until the knowledge holds together again.
- The hook never blocks the agent: it runs after the edit, and it exits with 0 whatever happens. What went wrong goes to standard error, which Claude Code shows in its debug log only.
- What each agent of a session was given in each repository is kept outside the repository, in a directory per session under the directory that `SOROE_SESSION_MEMORY` names, or else in `soroe-sessions` under `XDG_RUNTIME_DIR`, or else under the temporary directory of the system. On Unix, soroe creates each of those directories so that only their owner can open them and each file so that only its owner can read it, and it refuses `soroe-sessions` or the directory of a session when others can open it. A directory named by `SOROE_SESSION_MEMORY` that already exists keeps the permissions it has. A session id or agent id other than 1 to 128 ASCII letters, digits, `-` and `_` is not kept, and its decisions are delivered on every edit. Losing these files only means that decisions are delivered again. soroe never deletes them.
- The hook stays silent for a path inside a `.git` directory. It does not see edits made through `Bash`, and it does not know notebooks edited with `NotebookEdit`, whose path field the documentation does not describe.
- Two conditions decide whether Claude Code runs the hook at all. In an interactive session, Claude Code holds back hooks from every settings file until the workspace trust dialog is accepted for the folder; a `-p` or SDK session treats the folder as trusted ("Workspace trust" in the documentation of hooks). And Claude Code reads the shared `.claude/settings.json` from the session's primary working directory, so a session started in a subdirectory does not get a file committed at the repository root (`https://code.claude.com/docs/en/settings.md`). The other known limits are in D-0040.

This repository does not install the hook yet, because `soroe` is not on anyone's `PATH` until the binary can be installed. Installing it here is the next step once it can.

## What is not built yet

The journal, threads, candidates and their promotion queue, delivery to harnesses beyond the MCP server and the hook of Claude Code, the delivery canary and the desktop application are described in [architecture.md](architecture.md) and do not exist yet. Until they do, a pull request plays the part of the promotion queue and its description carries the intent record ([D-0021](decisions/D-0021-every-pull-request-carries-an-intent-record.md)), which the gate `intent-record` checks.
