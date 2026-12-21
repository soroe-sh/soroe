---
id: D-0043
title: "The root of a repository is the nearest working tree of git, and --root names it"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0043: The root of a repository is the nearest working tree of git, and --root names it

## Decision

Without `--root`, soroe finds the root as git does: the directory it runs in or the nearest one above it that holds `.git`, a directory or a file, so a linked worktree and a submodule are roots of their own. The walk stops at a directory where git keeps a repository, such as a bare repository or `.git` itself, and does not go up into a directory that `GIT_CEILING_DIRECTORIES` names. Where it finds no working tree, soroe says so and exits with 2. It does not run git to find the root.

`--root` names the root itself, not any directory inside it. A directory below the top of a working tree that holds no knowledge files is refused with the root to name instead. A directory that holds knowledge files is read even when it is in no git repository.

A path typed on the command line is read from the directory the command runs in, or from the root when `--root` names it. An absolute path is read when it is inside the root. A path that leaves the repository is refused with exit code 2.

The hook of Claude Code finds the repository of an edited file with the same walk, from the directory of the file.

## Why

A person who runs `soroe check` from a subdirectory means the repository they stand in, as with git. Reading the subdirectory as if it were the root reports problems that do not exist. Stopping at the nearest working tree, also a nested one without knowledge, is what git does: the knowledge of an outer repository does not govern a repository vendored inside it. A monorepo is one repository with one set of knowledge at its top, and its scopes divide it by path.

Walking the directories, rather than asking `git rev-parse --show-toplevel`, keeps `check`, `board` and `context` working where git is missing or slow, costs no process, and gives the command line and the hook one rule. It reads neither `GIT_DIR` nor `GIT_WORK_TREE`: a layout that needs them names its root with `--root`.

`--root` stays, by the owner's word, because it reads better than git's `-C`. It names the root so that a script that gives it keeps the meaning it had, and so that a mistake, such as a subdirectory, is refused instead of read as an empty repository.

## Check

The unit tests of `find_root`, `paths_given` and `Standpoint`, `crates/soroe-core/tests/root_finding.rs` and `crates/soroe-cli/tests/root_discovery.rs` show it. No gate checks it.
