---
id: D-0024
title: AGENTS.md is the only instruction file for agents
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0024: AGENTS.md is the only instruction file for agents

## Decision

Instructions for agents live in `AGENTS.md` and nowhere else. The repository holds no `CLAUDE.md`, as a file or as a link, at the root or in a subdirectory. `AGENTS.md` stays short: it points to the decisions and the gates instead of repeating them.

## Why

`AGENTS.md` is the standard that harnesses share, and Claude Code reads it when a project has no `CLAUDE.md`. A second file, even a link, is one more thing that can drift or break. A `CLAUDE.md` that links to `AGENTS.md` was considered and ruled out for that reason.

This relies on a Claude Code recent enough to read `AGENTS.md`. An older one loads no instructions here, and nothing in this repository can detect that.

## Check

The gate `agents-only`.
