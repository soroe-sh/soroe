---
id: D-0040
title: Claude Code hooks push the decisions in force for an edited file once per session
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0040: Claude Code hooks push the decisions in force for an edited file once per session

## Decision

soroe pushes the decisions in force for a file into Claude Code when the agent edits it. A `PostToolUse` hook on `Edit|Write`, installed by `soroe hook install claude-code` into `.claude/settings.json`, hands the agent the decisions in force for the edited file.

Each decision is given once per session, agent and repository, and again when its title, its status or the text of its `## Decision` section changed since. Only what was actually shown counts as given: a decision whose text did not fit this time comes with a later edit. A decision whose text can never fit, whatever the file edited, is given by its id, its title and where to read it, and counts as given. A delivery stays within 9,000 UTF-16 code units, under the cap of 10,000 characters that Claude Code puts on the context a hook adds.

A problem in the knowledge stops every delivery in that repository until the knowledge holds together again, and the agent is told of it once.

The hook never blocks the agent. It always exits with 0, whatever happens.

The memory of what was given lives outside the repository, never in something that git shows. soroe never chooses for it a directory that other users can write: by default it lives in a directory of the user, under `XDG_RUNTIME_DIR`, `XDG_STATE_HOME` or `HOME`, never in the temporary directory of the system. The user can name another directory with `SOROE_SESSION_MEMORY`. When there is no place for it, nothing is remembered and every edit delivers again. Losing it only costs a repeated delivery.

A `compact` or a `clear` makes soroe forget what the main agent of the session was given, since the context that carried it is gone. What a subagent was given is not forgotten on `compact` or `clear`.

On every start of a session, whatever its source, the same hook also names the session for commits in `SOROE_SESSION`, as D-0041 says.

Everything specific to Claude Code stays in the surface crate `soroe-hooks`, so that another harness reuses the use case unchanged.

This repository does not install the hook yet.

How it works and its known limits are in the section "Pushing decisions into Claude Code" of `docs/README.md`.

## Why

The ticket T-0014 asks for the decisions to reach an agent at the moment it touches a file, without the agent looking for them (D-0006). Pushing after the edit keeps soroe out of the way: a `PostToolUse` hook cannot block by construction, so a bug in soroe, a missing binary or a broken knowledge file can cost a notice but never an edit (D-0028: capture is local and never blocks). Pushing a decision once per session keeps the context of the agent small, and forgetting after a compaction or `/clear` puts the decisions back once the text that carried them is gone. Keeping the rule in the domain and the harness in a surface crate lets the next harness reuse the use case unchanged (D-0026, D-0027). The memory is a cache outside git because git is the source of truth and a session is personal and short-lived (D-0010).

## Check

The gate `layering` keeps `soroe-hooks` from naming the infrastructure, even as a bare path segment such as `self::infrastructure`, the file system, the network, the environment, processes, `std::io` or a printing macro, called or not, and refuses glob imports of `std` and `soroe_core`. The unit tests hold the rules: `DeliveryRecord`, `Form` and the ids in the domain; the use cases with ports in memory (two repositories that share ids in one session, a subagent and the main agent of one session, forgetting the main agent only, nothing kept until the surface says what it showed); `SessionFiles` (two writers at once, a hostile id, a garbled file, a record of another repository under the same name, forgetting, forgetting past a record held by another process, a lock held too long, private directories and files, the order of the default places with each variable present, absent, relative or empty, no place at all, a directory others can open, that is a symbolic link or that another user owns, for the directories `soroe` and `sessions` and for a session, on an edit and on forgetting, which creates nothing where nothing was kept, the user soroe runs as told without leaving a file behind, and a record that is a symbolic link, dangling or not, a hard link, a directory or a socket, the socket skipped with a message where the path of the temporary directory is too long for one, each leaving the file it points to unchanged); `Checkouts` (the canonical root, a path inside `.git`); the replacement of a whole file (a symbolic link followed, permissions kept, no temporary file left); and the module `claude_code` and its wording (its input with `agent_id`, its output, the budget filled in order with a skipped text, a text that can never fit whatever the path, the announcement of the rest, 1,500 decisions, control characters, the replacing decision, the merge of the settings with the shell form and other events, numbers that would change and a byte order mark). `crates/soroe-cli/tests/claude_code_hook.rs` runs the binary: install and install again, merge and refusals, a root that does not exist and one without knowledge, one delivery per session and per decision, two repositories with the same ids in one session, a subagent, a second scope, `resume` that keeps and `compact` and `clear` that forget the main agent only, every decision in full exactly once over a few edits, an oversized decision beside a short one, a decision a proposed one would replace, a standard output whose reader is gone, which records nothing, a path inside `.git`, eight edits of one session at once that deliver once, and exit code 0 on malformed input, an empty input, bytes that are not UTF-8, a file outside every repository, knowledge with problems, knowledge that cannot be read, a memory that cannot be written and no place for the memory at all, which delivers on every edit and uses no temporary directory, a memory under `.local/state` when only `HOME` is set, and a symbolic link planted in the memory, also in a directory of another user when the test runs as root, which leaves its target unchanged while the decisions still come. Nothing checks that a crash while writing the settings leaves the old file: the order of the steps is what holds it.
