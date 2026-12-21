---
id: D-0007
title: "AI explores, deterministic checks lock"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0007: AI explores, deterministic checks lock

## Decision

Non-deterministic work, such as an agent browsing the application or an AI review, is used to discover problems. Each problem found becomes a deterministic test that is replayed on every change. A non-deterministic check never blocks a merge.

## Why

Exploration finds what nobody thought to test. Only a replayed test keeps it found.

## Check

None yet.
