---
id: T-0021
title: Set up a repository with soroe init
status: in-progress
scope: cross-cutting
date: 2026-12-21
decisions: [D-0028, D-0016]
after: [T-0020]
---

# T-0021: Set up a repository with soroe init

## Goal

A team that adopts soroe should need one command. D-0028 already counts on `soroe init` to install the hooks. It also has to write the skeleton that soroe reads.

## Done when

- `soroe init` writes the folders of knowledge and tickets, a first scope, `AGENTS.md`, the pull request template and the CI step, and says what it wrote.
- It installs the git hook and the hook of the harness it finds, or says which it left out and why.
- It changes nothing that is already there, and a second run writes nothing.
- A repository set up this way passes `soroe check`.
