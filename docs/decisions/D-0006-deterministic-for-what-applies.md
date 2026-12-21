---
id: D-0006
title: "Deterministic for what applies, probabilistic for what helps"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0006: Deterministic for what applies, probabilistic for what helps

## Decision

Context that an agent must receive is routed deterministically: the files it touches give the scope, and the scope gives the decisions in force. Semantic search is used only for context that helps: similar lessons, abandoned threads, search by people.

## Why

Retrieval by similarity returns an item or misses it, and nobody knows which. A decision that binds cannot depend on a similarity score.

## Check

None yet: the routing does not exist.
