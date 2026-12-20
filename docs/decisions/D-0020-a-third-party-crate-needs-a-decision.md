---
id: D-0020
title: A third-party crate needs a decision
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0020: A third-party crate needs a decision

## Decision

The workspace starts with the standard library only. Adding a third-party crate takes a decision that names the crate and says why it is needed.

## Why

Each dependency is a choice about the stack. That choice belongs to the scope owner, not to whoever needed one function. At this stage the choices are cheap to defer.

## Check

None yet. Candidate: a test that `Cargo.lock` holds only the crates named in accepted decisions.
