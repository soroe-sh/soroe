---
id: D-0004
title: "AI writes checks, it does not judge"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0004: AI writes checks, it does not judge

## Decision

Compilation, tests, lint and architecture tests are the gates. AI review is a last net and never a gate. Where a decision has no check, the job of AI is to write one: a lint rule or a test, reviewed once by a person, then run on every change.

## Why

Deterministic checks give the most value for the least cost. AI review is uneven: it skips skills, ignores parts of the code base and depends on each person's harness.

## Check

None yet.
