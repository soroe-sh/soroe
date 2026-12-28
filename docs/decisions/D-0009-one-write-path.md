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

The gate `layering` refuses a file of `crates/soroe-mcp/src` that names the infrastructure of `soroe-core`, and a file of `crates/soroe-cli/src` other than `main.rs` that does. A surface can still read knowledge by its own means without naming the core, for instance with `std::fs` in `soroe-cli`: only review catches that.
