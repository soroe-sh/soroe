---
id: D-0017
title: Knowledge files are Markdown with strict front matter
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0017: Knowledge files are Markdown with strict front matter

## Decision

A decision, a scope or a gate is one Markdown file under `docs/decisions`, `docs/scopes` or `docs/gates`. The file opens with flat front matter in a strict subset of YAML. An unknown key or a malformed line is an error, never ignored. A link between two items is declared on one side only. The format is described in `docs/README.md`. It is version 0 and expected to change.

## Why

Markdown with front matter is what forges render and what harnesses already read. Strictness prevents silent loss: with a lenient parser, a stray `: ` in a description can unload a rule without anyone noticing. One file per item keeps merge conflicts rare. Declaring a link once means it cannot contradict itself.

## Check

The gate `knowledge-check` applies the format to this repository. The gate `rust-tests` proves the parser on violations.
