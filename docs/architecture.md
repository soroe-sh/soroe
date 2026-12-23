# Architecture

This file explains. The decisions in [`decisions/`](decisions) rule. Most of what is described here is not built yet: the last section says what exists.

A single core receives every write. Git stores, projections rebuild, and execution is optional.

```mermaid
flowchart TB
  subgraph surfaces [Surfaces]
    cli[CLI]
    mcp[MCP]
    hooks[Hooks]
    app[Desktop app]
    chat[Project conversation]
    art[Artefacts]
  end
  core[Core library: knowledge model, integrity rules, one write path]
  subgraph git [Git, the source of truth]
    files[Knowledge files in the repository]
    refs[Journal on dedicated refs]
  end
  proj[(Projections: board, search, graph)]
  exec[Execution on a cluster, optional]
  surfaces --> core
  core --> files
  core --> refs
  refs --> proj
  files --> proj
  core -. later .-> exec
```

The surfaces write through the same core, so the integrity rules apply the same way everywhere ([D-0009](decisions/D-0009-one-write-path.md)). soroe works locally with no server. A server and a cluster add real time, web access and agent runs.

## Domain model

The scope is the central object: every piece of knowledge belongs to a scope, and the scope carries authority ([D-0011](decisions/D-0011-scopes-carry-authority.md)).

### Scopes

| Scope | Typical content | Authority |
| --- | --- | --- |
| Cross-cutting | Stack, conventions, security, CI | Architect |
| Bounded context | Business rules, language, invariants | Owner of the context |
| Platform | Deployment, environments, observability | Operations |
| Personal | Preferences, way of working | Oneself |

- A scope defines who validates, where it applies (paths in the repository) and who receives it.
- A context inherits from the cross-cutting scope. Departing from it takes an explicit waiver, never an overwrite.
- A contract between two contexts belongs to both owners.
- Knowledge with no scope goes up to the cross-cutting scope.
- The context to push to an agent is deduced from the files it touches. `soroe context` gives it for a list of paths, the MCP tool `context_of_paths` gives it to an agent that asks, and the hook of Claude Code pushes it to the agent after each edit, each decision once per session, agent and repository ([D-0040](decisions/D-0040-claude-code-hooks-push-the-decisions-in-force-once-per-session.md), proposed).

### Relations

| Source | Relation | Target |
| --- | --- | --- |
| Decision | applies to | Scope |
| Decision | replaces | Decision |
| Gate | enforces | Decision |
| Skill | derives from | Decision |
| Thread | produced | Commit, merge request, artefact |
| Intent record | relies on | Decision |
| Candidate | is promoted to | Decision, procedure or fact |

The schema is small and closed. An edge is declared by a person or derived mechanically. An edge proposed by AI goes through promotion.

### Integrity queries

- Which decisions have no gate?
- Which skills derive from a replaced decision?
- If this decision changes, which scopes and which code are affected?
- Which gates have never failed on a known violation?
- Which rules has a given harness not loaded?

### Life cycle of a piece of knowledge

1. **Capture**: an agent session, a plan annotation, a ticket comment, a conversation message.
2. **Candidate**: proposed with its origin and, if possible, with its check already written.
3. **Review**: by an owner of the scope. Recurrence across people orders the queue.
4. **Promotion**: the knowledge enters team memory.
5. **Distribution**: pushed to every harness in the scope.
6. **Verification**: a check in CI, with drift reported.

### Thread states

To do, in progress, needs a human, done, abandoned with its reason. An abandoned thread keeps the option that was discarded and why.

The state of a ticket belongs to the journal. Until the journal exists, a ticket carries its state in its own file, and `soroe board` lists the tickets by state. Deriving the state from events, so that nobody moves a card, waits for the journal too.

## Storage

Git is the source of truth, and any database beside it is a disposable index ([D-0010](decisions/D-0010-everything-rebuilds-from-git.md), [D-0012](decisions/D-0012-knowledge-in-files-journal-on-git-refs.md)).

| Data | Location | Reason |
| --- | --- | --- |
| Decisions, rules, skills, scopes | Files in the repository | Reviewed by merge request. A decision changes in the same merge request as the code it governs |
| Ticket text | Markdown files in the repository | Readable with no tool, reviewed like the rest |
| Journal: events, messages, threads, ticket state | Dedicated git refs, append-only | Many writers append continuously, and their state must not fork with the code branches |
| Raw session transcripts | The machine, or a separate private repository | Large, possibly holding secrets, and git does not forget. Only the distillate is shared |
| Test screenshots and videos | Object storage, with the hash in git | Too heavy for git |
| Projections (board, search, graph) | SQLite or Postgres | Rebuildable at any time |

- **Concurrency.** Each writer appends to its own ref. Reading is taking the union. There is no conflict.
- **No data merge.** Events are immutable, and state is recomputed.
- **Time travel.** The state of the rules at a given date can be replayed, which helps in an audit.
- **Confidentiality.** One repository per level. The boundary between personal and team is a repository boundary.
- **Personal data.** It never enters the journal.
- **Semantic search and graph.** Two derived indexes. The graph carries integrity, search helps to find.

**Plan B.** If concurrency between agents becomes a measured problem, another adapter plugs in behind the journal port, which has three operations: append, read from a position, subscribe.

**Accepted limit.** The git commit is the point of truth, so the board lags by a few seconds.

## Surfaces

One Rust library, six surfaces, one write path ([D-0013](decisions/D-0013-a-rust-core-with-the-cli-and-mcp-first.md)).

| Surface | Audience | Role | Needs a server |
| --- | --- | --- | --- |
| CLI | Developers, scripts, CI | Queries, history, state diff, blame, integrity checks | No |
| MCP | Agents, in every harness | Read the context of the scope, open a ticket and change its status, propose a candidate, write in a thread | No |
| Hooks | Harnesses | Push context at the start of a session, capture its end | No |
| Desktop app | Developers | Board, thread view, decision graph. Read-only first | No |
| Project conversation | The whole team | A thread with several authors and an LLM, from which tickets and merge requests come | Yes, a real-time relay |
| Artefacts | Non-developers | Reports, maps and presentations generated from the journal | Yes, web access |

### Hooks per harness

Gathered in December 2026. Harnesses change fast: check each line again before relying on it.

| Harness | Mechanism | Pitfall |
| --- | --- | --- |
| Claude Code | JSON hooks on session and tool events. `soroe hook install claude-code` uses `PostToolUse` and `SessionStart`, which also exports `SOROE_SESSION` through `CLAUDE_ENV_FILE` | The `@AGENTS.md` import is only expanded in the launch directory. A `PostToolUse` hook on `Edit\|Write` does not run for files that `Bash` changes |
| Codex | `.codex/hooks.json`, with equivalent events | An unmanaged hook must be approved by the user, and `AGENTS.md` has a size budget |
| Cursor | `.cursor/hooks.json`, and it also loads Claude Code hooks | Imported gates can be bypassed silently |
| OpenCode | TypeScript or JavaScript plugins, with no JSON configuration | It takes code |

A hook stays local: it is fast feedback, not a guarantee. The only control point that does not depend on the harness is git and CI.

This is why soroe does not wrap or forbid git commands. Hooks capture the session and link it to the commit: the git hook `prepare-commit-msg` that `soroe hook install git` installs adds a `Soroe-Session` trailer naming the session that `SOROE_SESSION` holds ([D-0041](decisions/D-0041-a-git-hook-names-the-session-of-each-commit-in-a-trailer.md), proposed), and a required check on the merge request refuses work that has no intent record ([D-0028](decisions/D-0028-agents-keep-using-git.md)).

### Tickets and chat

- **Native.** A ticket is a Markdown file that soroe reads and writes. For a team free to choose its tools, soroe replaces the tracker.
- **Mirror.** The tool in place stays the front for non-developers. One direction per field, never two writers on the same field.
- **Closing.** A closed ticket triggers the distillation of its comments into candidates.

### Endless conversation

A project has one conversation, and it splits along scopes only. A subject is a thread, never a second conversation ([D-0030](decisions/D-0030-one-conversation-per-scope-one-thread-per-subject.md)).

The context of each reply is assembled from the decisions of the scope, the state of the thread, the latest exchanges and recalls from search. The agent answers when mentioned. Authority by scope decides what a request can trigger.

| Moment | What happens |
| --- | --- |
| Someone asks for something | soroe proposes a thread in the conversation, with its scope, its goal and what done means |
| A thread like it already exists | soroe proposes to join it instead |
| An owner of the scope confirms | The thread exists as a ticket, as an event in the journal and as a card in the conversation |
| The same question deserves several attempts | The threads are declared as alternatives. One is kept, the others are abandoned with their reason |
| The thread ends | One line returns to the conversation with the result and its merge request |

## What exists today

| Part | State |
| --- | --- |
| `crates/soroe-core` | Reads decisions, scopes, gates and tickets from files, with the text of each decision, and checks that they hold together. Says which scopes a path belongs to and which decisions are in force there, gives one decision and lists the tickets by status. Keeps the goal and the conditions of each ticket, and says which gates enforce a decision, which decisions replace it and which are in force in a scope. Creates a ticket and changes its status. Names the session of a commit in a trailer that git writes, and installs the git hook beside a hook already there. Plans the set-up of a repository and writes only what is missing |
| `crates/soroe-mcp` | The MCP server: four read-only tools that say which decisions apply to paths, give one decision in full, list the tickets and run the check, and two that write: open a ticket and change its status, through the same use cases as the command line. It speaks the protocol revision `2026-07-28` and the two revisions with a handshake before it, on standard input and output |
| `crates/soroe-ui` | A read-only page on the local machine: the board, each ticket, the decisions, the gates, the scopes and the problems, served on `127.0.0.1` by `soroe ui` with the standard library alone. It stands where the desktop app will, and shows its read-only views ([D-0039](decisions/D-0039-the-first-interface-is-a-read-only-local-page.md), proposed) |
| `crates/soroe-hooks` | The hook of Claude Code: after an edit, it hands the agent the decisions in force for the file that this agent of its session has not been given yet in that repository, as many in full as fit and the rest with a later edit, never blocks, and forgets for the main agent after a compaction or `/clear`. On every start of a session it exports `SOROE_SESSION` for the commits of the session. It also merges the hook into `.claude/settings.json`, refusing a file it would change ([D-0040](decisions/D-0040-claude-code-hooks-push-the-decisions-in-force-once-per-session.md), proposed). It is not installed in this repository yet |
| `crates/soroe-cli` | `soroe init`, which sets up a repository, `soroe check`, `soroe gates`, `soroe board`, `soroe context`, `soroe intent`, `soroe ticket new`, `soroe ticket status`, `soroe mcp`, which starts the MCP server, `soroe ui`, which serves the local page, and `soroe hook install claude-code` and `soroe hook claude-code`, and `soroe hook install git`, `soroe hook uninstall git` and `soroe hook git`, the git hook that adds a `Soroe-Session` trailer to a commit made in a known session, keeps a hook already there and runs it first, and never blocks a commit. It is not installed in this repository yet |
| Everything else on this page | Not built |

The model in the code is smaller than the one above on purpose: it has decisions, scopes, gates and tickets, and the relations `applies to`, `replaces`, `enforces`, `inherits`, `decisions` and `after`. The rest arrives with the step of the [roadmap](roadmap.md) that needs it.

## How the code is laid out

The code follows domain-driven design first, then SOLID, then design patterns where a problem calls for one ([D-0026](decisions/D-0026-code-follows-ddd-then-solid-then-design-patterns.md)). Dependencies point inward ([D-0027](decisions/D-0027-the-core-has-layers-and-dependencies-point-inward.md)), and the gate `layering` refuses anything else.

| Layer | Holds | Depends on |
| --- | --- | --- |
| `soroe-core`, `domain` | Decisions, scopes, gates and tickets, the knowledge they form together, the integrity rules, the context of a path, the rules for opening a ticket and changing its status, the intent record, what each agent of a session has been given and what counts as given, the session reference and the trailer that names it in a commit, which message takes it, whether a message holds text, the rule that git may change a message by that one trailer line and nothing else, the versions of the hook script that soroe has written, and the plan that installs the git hook beside a hook already there, finishes or undoes an install that stopped half-way and leaves a hook of soroe that someone edited, and what a set-up repository holds: the plan of `soroe init`, its items and their outcomes, the forge of a remote, the owners of a scope as forge logins, and the texts it writes | Nothing |
| `soroe-core`, `application` | The use cases, such as the check, the context of paths, one decision, the tickets by status, the intent record check, opening a ticket and changing its status, briefing an agent on an edited file, keeping what it was shown once the surface has shown it, forgetting what the main agent of a session was given, exporting the session for commits, marking a commit message, installing and removing the git hook, and planning and carrying out the set-up of a repository, and the ports they need | The domain |
| `soroe-core`, `infrastructure` | The adapters behind the ports: the knowledge files and their front matter, read and written, the system clock, the pull request description read from standard input, the checkouts that say which repository holds a file or the directory a command runs in, found by walking up to the nearest `.git` without running git, the session files that keep what each agent of a session was given in each repository, outside the repository, in a directory of the user that they choose from the values of a few variables and never in the temporary directory of the system, a lock that waits a bounded time, shared by the tickets and the session files, the replacement of a whole file through a temporary file, used for the settings of Claude Code, the commit message and the git hook, the file that `CLAUDE_ENV_FILE` names, the files of the hooks directory, the working tree where `soroe init` creates files without ever writing over one, the directories of `PATH`, and git itself, the one adapter that starts a process: it passes its arguments as a list, never through a shell, and gives up on git after 5 seconds, counted once for the run and the reading of its output, without waiting for a process that git started and left behind | The application and the domain |
| `soroe-mcp` | The MCP server, in three parts kept apart: the JSON-RPC framing of lines, the protocol with its versions, methods and errors, and the tools, each of which turns arguments into a use case and its answer into content | The application and the domain, never the infrastructure: it receives its adapters. JSON through `serde_json` ([D-0036](decisions/D-0036-json-is-read-and-written-with-serde-json-in-surface-crates.md), proposed) |
| `soroe-ui` | The local page, in three parts kept apart: HTTP, which reads a request and writes a response, the routing, which says what each address shows, and the views, each of which turns the domain into HTML and is a `Page` added beside the others | The application and the domain, never the infrastructure nor the file system: it receives its source. The network through the standard library |
| `soroe-hooks` | The hooks of harnesses, one module each, Claude Code first: its input, its output and its settings file, beside a wording of the delivery that any harness can use, which fits the delivery to a budget and says which decision it showed in which form | The application and the domain, never the infrastructure, the file system, the environment, processes or any input and output: it names none of them, receives its workspace and its session memory, and `soroe-cli` prints its answer. The gate `layering` shows that it names no input or output, not that a value handed to it can do none. JSON through `serde_json` |
| `soroe-cli` | Arguments, read with `clap` through its builder ([D-0044](decisions/D-0044-the-command-line-is-parsed-with-clap.md), proposed) and turned into one `Command` value, presentation, and the composition root that chooses the adapters, also for `soroe mcp`, `soroe ui` and the hook, where it reads standard input, prints the answer and only then has the record kept, writes the settings file and reads the variables that say where the session memory lives, `SOROE_SESSION_MEMORY`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, `HOME` and `LOCALAPPDATA`, to hand their values to the session files, `CLAUDE_ENV_FILE` and `SOROE_SESSION`, for the hook of Claude Code and the git hook, and the current directory and `GIT_CEILING_DIRECTORIES`, to find the root of the repository when `--root` does not name it | The application, `soroe-mcp`, `soroe-ui`, `soroe-hooks`, and the infrastructure in `main.rs` only |

| Pattern | Where | Why |
| --- | --- | --- |
| Value object | `DecisionId`, `ScopeId`, `GateId`, `TicketId`, `Day`, `AtLeastOne`, `TextLine`, `StatusChange`, `PathPattern`, `RepositoryPath`, `SessionId`, `AgentId`, `Recipient`, `HarnessName`, `SessionReference`, `SessionTrailer`, `MessageSource`, `Owner` | An id, a date, a list that must not be empty, a path pattern or a path in the repository is checked once, when it is built, and cannot be wrong afterwards |
| Aggregate | `Knowledge` | It owns every decision, scope, gate and ticket, refuses two items with the same identity, decides whether a new ticket or a status change is allowed, and what a status change records, and says which scopes and decisions apply to a path |
| Aggregate | `DeliveryRecord` | It holds what one agent of a session has been given in one repository, offers from the knowledge only the decisions not given yet, with the proposed decisions that would replace each, counts as given only what `Form::counts_as_given` says of what was shown, and says whether problems with the knowledge were already reported |
| Port and adapter | `KnowledgeSource` and `TicketStore`, implemented by `KnowledgeFiles`, `Clock`, implemented by `SystemClock`, `DescriptionSource`, implemented by `StandardInput`, `Workspace` and `RepositoryLayout`, implemented by `Checkouts`, `SessionMemory`, implemented by `SessionFiles`, `SessionEnvironment`, implemented by `EnvironmentFile`, `CommitMessage`, implemented by `CommitMessageFile`, `Trailers` and `GitRepository`, implemented by `Git`, `HookFiles`, implemented by `GitHookFiles`, `WorkingTree`, implemented by `WorkingTreeFiles`, `Remotes`, implemented by `Git`, `Programs`, implemented by `SearchPath`, and `HarnessHook`, implemented by `ProjectSettings` of `soroe-hooks` | The use cases do not know that knowledge lives in files or where today comes from. A test reads and writes in memory, and the journal can plug in later |
| Strategy | The list of integrity rules, the way each kind of file is read, the tools of the MCP server behind the `Tool` trait, gathered in a `Toolbox`, and the views of the local page behind the `Page` trait | A new rule, a new kind, a new tool or a new view is added beside the others, without editing them |

A broken rule leaves the domain as a violation, which names an item and one of its attributes. The application turns it into a finding with a file and a line, using the locations that the source recorded while reading.
