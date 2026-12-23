---
id: D-0035
title: Scope paths use a small pattern syntax of their own
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0035: Scope paths use a small pattern syntax of their own

## Decision

The `paths` of a scope are written in a small syntax: segments separated by `/`, relative to the repository root, where `*` stands for any characters inside one segment and a whole `**` segment for any number of segments, none included. Matching is case sensitive. Anything else that looks like a glob, such as `?`, `[`, `{`, `\`, a leading `!`, a leading or trailing `/`, an empty segment, a segment that starts or ends with whitespace, `.` or `..`, is refused. This is not the syntax of `.github/CODEOWNERS` or `.gitignore`.

The scopes of a path are every scope with a pattern that matches it, then the scopes they inherit from, each once. A scope comes before the scope it inherits from, and scopes with chains of `inherits` of the same length are in id order. A path that no pattern matches belongs to no scope, and no decision applies to it through a scope.

## Why

A scope says which decisions reach an agent from the files it touches (D-0011). A pattern that a reader understands one way and soroe another would send the wrong rules, without any error. A small syntax that is refused when it does not fit cannot be misread. The syntax of CODEOWNERS has rules that are easy to get wrong, such as a pattern without `/` matching at any depth, and soroe does not need them yet.

## Check

The gate `knowledge-check` refuses a pattern that cannot be read. The matching rules are held by the unit tests of `PathPattern`. Matching time is polynomial in the length of the pattern and of the path.
