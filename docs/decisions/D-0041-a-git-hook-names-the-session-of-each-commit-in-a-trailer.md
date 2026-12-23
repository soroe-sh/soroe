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

A commit made in a known agent session carries a trailer `Soroe-Session: <harness>:<session id>`, such as `Soroe-Session: claude-code:abc123`. The harness is lowercase ASCII letters, digits and `-`, and the session id is checked as D-0040 checks it, so the value can never carry a line break or another trailer.

A harness hook exports `SOROE_SESSION`, and the git hook `prepare-commit-msg`, installed by `soroe hook install git`, reads it. Without the variable, or with a value soroe refuses, nothing is added.

soroe asks git rather than reimplementing it: git says where the hooks live, and git writes the trailer. soroe changes a message by that one line or not at all: an answer of git that changes anything else is not written. Asking git is not wrapping it: the commands people and agents run stay untouched (D-0028).

A hook already in place is kept under another name and runs first, with the same arguments, so it can still stop a commit. The install leaves no moment without a hook where the file system allows a second name, and an install that stopped half-way is finished by the next install or undone by an uninstall. Only the exact scripts that soroe wrote count as soroe's: an edited one is left alone.

Nothing here ever blocks a commit. The hook ends with 0 whatever happens, and leaves alone an empty message and one still to be written in the editor, so git refuses an empty commit as before.

The trailer is evidence, not proof. Anyone can write it. A commit outside a session, in a fresh clone, written in an editor or from a template, made by `git rebase --apply` or by a client that does not inherit the environment lacks it. One trailer is the plain case, not an invariant: a rebase or a cherry-pick in a session adds that session's trailer beside an earlier one, and an amend in another session adds a second. The enforcement stays at the merge, as D-0028 says.

Details and limits: "Linking each commit to its session" in `docs/README.md`.

## Why

D-0028 asks for capture to be local and for each commit to carry a trailer naming the session that made it, and the ticket T-0015 asks for the hook that adds it. The environment is the one channel that a harness and git share without either knowing the other. Git's rules for where a trailer block starts, comment lines, the scissors line and existing trailers, and for where hooks live, with `core.hooksPath`, worktrees and `.git` files, are git's own, and a copy in soroe would drift. Keeping the hook that was there and running it first means installing soroe never changes what a team's hooks do.

## Check

No gate. The unit tests hold the rules: the session reference and its refusals, which name the rule and never the value, the trailer, the export line, which message source takes the trailer and when a message holds text, the comparison that accepts an answer of git only when it adds that one line, the known versions of the script, the plan that keeps an existing hook, finishes or undoes an interrupted install and leaves an edited hook of soroe, the time limit on git, and the use cases with ports in memory. `crates/soroe-cli/tests/git_hook.rs` runs real git in scratch repositories, also with a line `---` in the message, with a configuration of trailers that changes more than the trailer, with a symbolic link as the existing hook, after an interrupted install, and with a fake git that leaves a process holding its output.
