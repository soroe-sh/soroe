---
id: D-0009
title: One write path
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0009: One write path

## Decision

The CLI, the MCP server, the hooks and any interface go through the same core library, `soroe-core`. No surface reads or writes knowledge by its own means.

## Why

The integrity rules apply the same way everywhere only if they live in one place.

## Check

None yet. Candidate: an architecture test on the dependencies between crates.
