---
id: D-0045
title: "soroe init sets up a repository, writing only what is missing"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0045: soroe init sets up a repository, writing only what is missing

## Decision

A repository is set up for soroe when `docs/scopes` holds a scope file. There, an absent `docs/decisions`, `docs/gates` or `docs/tickets` reads as an empty one. Where `docs/scopes` holds none, `soroe check` reports one problem, that the repository is not set up, and names `soroe init`. No placeholder file is written to keep an empty folder.

`soroe init` runs in a git working tree and never runs `git init`. It plans everything, checks every precondition, then writes. It creates the knowledge folders, a scope `cross-cutting` over `**` when there is no scope, `AGENTS.md`, and, for a GitHub `origin` or `--forge github`, the pull request template and `.github/workflows/soroe.yml`. It installs the git hook, and the hook of Claude Code where `.claude` is or `--harness claude-code` asks. It creates each file so that it cannot write over one, and changes nothing that exists, a hook or settings included. A scope it writes needs `--owner`, a forge login: soroe never guesses an owner. Knowledge with problems is refused, as D-0033 says.

The texts it writes live beside the domain module `set_up` of `soroe-core`. The template is this repository's own file.

## Why

T-0021 asks for one command to adopt soroe. A clone holds no empty folder, so requiring the folders made every clone fail `check`; a `.gitkeep` would be a file soroe refuses in a knowledge folder. A repository without any scope has no owner, so it is not set up.

Writing only what is missing keeps a second run harmless and never loses a person's file. The commands `soroe hook install git` and `hook install claude-code` remain for changing a hook or settings that are there.

The texts are what a set-up repository holds, like the script of the git hook already in the domain, and one source keeps the template of this repository and of every other the same.

## Check

`crates/soroe-cli/tests/init.rs` runs the binary in fresh repositories: a clone passes `check`, a second run changes no byte, what is there is kept, the template equals this repository's, and the written workflow runs. Nothing else checks it.
