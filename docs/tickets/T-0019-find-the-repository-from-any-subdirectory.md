---
id: T-0019
title: Find the repository from any subdirectory
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0013, D-0016]
---

# T-0019: Find the repository from any subdirectory

## Goal

Run from a subdirectory, soroe reads the wrong directory and reports problems that do not exist. git finds its repository from anywhere inside it, and soroe should do the same. The option `--root` stays, by the owner's word, for the cases where the directory is named.

## Done when

- Every command that reads the repository finds its root from any directory inside it, without `--root`.
- A path given to a command is understood from the directory the command is run in.
- `--root` still names the repository, and a directory that is in no repository gives a message that says so and exit code 2.
- The hooks and the MCP server, which a harness or git starts from a directory of its own choosing, find the root the same way.
