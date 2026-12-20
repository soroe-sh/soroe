---
id: D-0018
title: "AGENTS.md is canonical, CLAUDE.md is a symlink"
status: rejected
scope: cross-cutting
origin: observed
date: 2026-12-20
---

# D-0018: AGENTS.md is canonical, CLAUDE.md is a symlink

## Decision

Instructions for agents live in `AGENTS.md` at the root. `CLAUDE.md` is a symbolic link to it. There is no harness-specific copy. `AGENTS.md` stays short: it points to the decisions and the gates instead of repeating them.

## Why

One file is read by most harnesses, and copies drift apart. Some harnesses truncate a long instruction file without warning, so a short file is the only one that arrives whole.

## Check

The gate `agents-symlink`.
