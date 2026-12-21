---
id: D-0036
title: "JSON is read and written with serde_json, in surface crates only"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0036: JSON is read and written with serde_json, in surface crates only

## Decision

A surface crate that reads or writes JSON, such as `soroe-mcp`, does it with the crate `serde_json`, through its `Value` type and the `json!` macro, without the `serde` derive. A test of a surface crate may use it too. `soroe-core` never depends on it, nor on any other crate: the core stays on the standard library, and JSON is a format of a surface, not of the domain.

The MCP server is written on `serde_json` and the standard library, as a synchronous loop over the lines of standard input. The official Rust SDK of the Model Context Protocol, `rmcp`, is not used: it brings an async runtime and a large tree of dependencies, while soroe serves four methods over one transport.

This choice is revisited when soroe needs the Streamable HTTP transport, server-to-client requests or subscriptions, or more of the protocol than the tools: then an SDK may cost less than keeping the protocol by hand. Deriving `serde` is revisited when the hand-written conversions between JSON and the model become a source of bugs.

## Why

D-0020 asks for a decision before any third-party crate. JSON has escapes, Unicode and numbers that are easy to get wrong, and a parser written here would be a second product to maintain, so one well-known crate is the cheaper choice. `serde_json` builds with four small crates beside it (`itoa`, `memchr`, `serde_core`, `zmij`) and no procedural macro. Keeping it out of the core keeps the rules free of any format (D-0026, D-0027).

## Check

The gate `layering` refuses a `[dependencies]`, `[dev-dependencies]` or `[build-dependencies]` table in `crates/soroe-core/Cargo.toml`. The gate `decided-crates` refuses a crate that a member of the workspace depends on and that no decision names.
