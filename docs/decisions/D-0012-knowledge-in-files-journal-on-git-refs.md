---
id: D-0012
title: "Validated knowledge in files, the journal on dedicated git refs"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0012: Validated knowledge in files, the journal on dedicated git refs

## Decision

Two kinds of data live in two places in git. Validated knowledge (decisions, scopes, gates, rules, skills) lives in files in the repository and changes through merge requests, with the code it governs. The journal (events, threads, tickets) will live on dedicated refs outside the code branches, append-only, with one ref per writer. Reading the journal is taking the union of those refs.

## Why

A decision should change in the same merge request as the code it governs, and the review is the promotion mechanism. The state of a thread must not fork with the code branches, and many agents must be able to write without conflict.

## Check

None yet: the journal is not built. Still open: how forges treat custom refs. If concurrency becomes a measured problem, another adapter plugs in behind the journal port.
