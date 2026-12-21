---
id: D-0041
title: A git hook names the session of each commit in a Soroe-Session trailer
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0041: A git hook names the session of each commit in a Soroe-Session trailer

## Decision

A commit made in a known agent session carries one trailer `Soroe-Session: <harness>:<session id>`, such as `Soroe-Session: claude-code:abc123`. The harness is lowercase ASCII letters, digits and `-`, and the session id is checked as D-0040 checks it, so the value can never carry a line break or another trailer.

The session reaches git through the environment. A harness hook exports `SOROE_SESSION` for the shell commands of the session, and the git hook `prepare-commit-msg`, installed by `soroe hook install git`, reads it. Without the variable, or with a value soroe refuses, nothing is added.

soroe asks git rather than reimplementing it: git says where the hooks of a repository live, and git writes the trailer into the message. Asking git a question is not wrapping git: D-0028 is about the commands that people and agents run, and those stay untouched.

A `prepare-commit-msg` hook already in place is kept under another name and runs first, with the same arguments, so a hook that stopped a commit still stops it.

Nothing here ever blocks a commit. The hook ends with 0 when soroe is missing, fails or refuses the session, and it leaves an empty message and a message still to be written in the editor alone, so that git refuses an empty commit as before.

The trailer is evidence, not proof. Anyone can write it, and a commit made with `--no-verify`, in a fresh clone or outside a session may lack it. The enforcement stays at the merge, as D-0028 says.

How it works, what was run to learn git's behaviour and the known limits are in the section "Linking each commit to its session" of `docs/README.md`.

## Why

D-0028 asks for capture to be local and for each commit to carry a trailer naming the session that made it, and the ticket T-0015 asks for the hook that adds it. The environment is the one channel that a harness and git share without either knowing the other. Git's rules for where a trailer block starts, comment lines, the scissors line and existing trailers, and for where hooks live, with `core.hooksPath`, worktrees and `.git` files, are git's own, and a copy in soroe would drift. Keeping the hook that was there and running it first means installing soroe never changes what a team's hooks do.

## Check

No gate. The unit tests hold the rules: the session reference and its refusals, the trailer, the export line, which message source takes the trailer, the plan that keeps an existing hook, and the use cases with ports in memory. `crates/soroe-cli/tests/git_hook.rs` runs real git in scratch repositories.
