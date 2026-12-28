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

`soroe init` runs in a git working tree and never runs `git init`. It plans everything, checks every precondition, then writes. It creates the knowledge folders, a scope `cross-cutting` over `**` when there is no scope, `AGENTS.md`, and, for a GitHub `origin` or `--forge github`, the pull request template and `.github/workflows/soroe.yml`. It installs the git hook, and the hook of Claude Code where `.claude` is or `--harness claude-code` asks. It creates each file so that it cannot write over one and appears whole or not at all, and changes nothing that exists, a hook or settings included. It refuses, before anything is written, a symbolic link at or on the way to a path it would write, and something of another kind there. It refuses too when a sparse checkout leaves out a committed file that it would read or write. A pull request template under any place and name that GitHub reads counts as the template. It installs the git hook only in the `.git/hooks` of the clone. A scope it writes needs `--owner`, a forge login: soroe never guesses an owner. Knowledge with problems is refused, as D-0033 says.

The texts it writes live beside the domain module `set_up` of `soroe-core`, inside the crate. The template is a copy of this repository's own, and a test keeps the two identical byte for byte.

A person installs soroe with one line kept in one constant, run outside the repository: `git clone --depth 1 https://github.com/soroe-sh/soroe soroe && cd soroe && cargo install --locked --path crates/soroe-cli`. Until soroe has releases, it installs the head of the default branch of soroe. The written workflow installs soroe the same way, in the temporary folder of the runner, but at one commit, the one that the `soroe` which writes it was built from. A `soroe` that does not know its commit leaves the workflow out.

## Why

T-0021 asks for one command to adopt soroe. A clone holds no empty folder, so requiring the folders made every clone fail `check`; a `.gitkeep` in each would be a file to write and to keep for nothing, since an absent folder reads as an empty one. A repository without any scope has no owner, so it is not set up.

soroe uses git's SHA-256 object format, and cargo cannot fetch such a repository, neither with its own git library nor with `net.git-fetch-with-cli`, so `cargo install --git` cannot install it. Installing from inside the clone makes the toolchain pinned in its `rust-toolchain.toml` build it, not whatever Rust the runner has.

The workflow names a commit because it runs in the CI of other teams: following a branch would let one bad commit of soroe reach all of them at once, with no change on their side. The commit is recorded when soroe is built, by the build script of `soroe-cli`.

Writing only what is missing keeps a second run harmless and never loses a person's file. The commands `soroe hook install git` and `hook install claude-code` remain for changing a hook or settings that are there.

The texts are what a set-up repository holds, like the script of the git hook already in the domain, and a test keeps the template of this repository and of every other the same, while the crate holds every text it needs, so that it can be packaged.

## Check

`crates/soroe-cli/tests/init.rs` runs the binary in fresh repositories: a clone passes `check`, a second run changes no byte, what is there is kept, the template equals this repository's, a write that fails half-way leaves nothing, and a symbolic link or something of another kind where it would write is refused before anything is written, and so is a committed file that a sparse checkout leaves out. For the written workflow, it compares the steps and the action with `.github/workflows/gates.yml` of this repository, checks that the step `install-soroe` installs the commit that the binary was built from, in the temporary folder of the runner, and runs the commands of the steps `knowledge-check`, `intent-record` and `amended-decisions` in a shell, in the repository it set up. No test runs the step `install-soroe`, which needs the network and minutes of compiling: it was run by hand from the public remote, on a branch that holds code. No test runs the workflow on GitHub Actions.
