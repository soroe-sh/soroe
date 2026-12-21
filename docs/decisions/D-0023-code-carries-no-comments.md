---
id: D-0023
title: Code carries no comments
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0023: Code carries no comments

## Decision

Source code and configuration files carry no comments: no line comment, no block comment and no documentation comment. The code must read alone. What a comment would have said goes into a name, a smaller function, a test, or a decision under `docs/decisions` when it is a reason that binds.

## Why

Nothing makes a comment change when the code beside it changes, so comments age badly and end up stating what is no longer true. A name, a type and a test are checked each time the code is built and run. A comment is not.

## Check

The gate `no-comments` refuses any comment in Rust files, in TOML and YAML files, in `CODEOWNERS` and in `.gitignore`. Markdown is documentation, not code, and is not covered.
