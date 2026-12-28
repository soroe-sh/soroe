---
id: T-0023
title: Generate the documents about the present from the code and the tests
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0048]
---

# T-0023: Generate the documents about the present from the code and the tests

## Goal

The reference of the commands, the list of gates and the layout of the crates are written by hand in docs/README.md, AGENTS.md and docs/architecture.md, so they can drift from the code. Generate them, and let a gate refuse a generated document that differs from its source.

## Done when

- The reference of the commands is generated from the command tree of soroe-cli.
- The list of gates in AGENTS.md is generated from docs/gates.
- docs/architecture.md is generated from the crates, or holds nothing about the present.
- A gate fails when a generated document differs from what the code gives, and was seen failing.
