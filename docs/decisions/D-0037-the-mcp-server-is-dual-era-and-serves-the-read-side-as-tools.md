---
id: D-0037
title: The MCP server is dual-era and serves the read side as tools
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0037: The MCP server is dual-era and serves the read side as tools

## Decision

`soroe mcp` speaks the Model Context Protocol on standard input and output. It serves the revision `2026-07-28`, which is stateless, and the two revisions with an `initialize` handshake before it, `2025-11-25` and `2025-06-18`. A client that asks for an older handshake revision is offered `2025-11-25`. A request that names a supported version in its `_meta` is served in the shape of that version, and a request without one is served in the shape agreed by the handshake.

It offers the tools capability and nothing else: no resources, prompts, logging or subscriptions. The tools are read-only for now: `context_of_paths`, `read_decision`, `list_tickets` and `check_knowledge`. Each one reaches the knowledge through a use case of `soroe-core`. What an agent can act on, such as knowledge with problems, an unknown decision, an argument that is wrong or a path outside the repository, comes back as a tool result marked as an error, with a message that says what to do. A request the server cannot read as a call to one of its tools is a protocol error. The text of a tool result is prose written for an agent, and `structuredContent` carries the data beside it: this departs on purpose from the SHOULD of the tools page that a tool returning structured content also returns the serialised JSON in a text block.

## Why

Agents in every harness should read the decisions where they work (T-0011). The newest revision is the one this server is built against, but a client written for an earlier revision opens with `initialize` and has no way to move forward, and the protocol lets a server serve both. Two handshake revisions are enough: `2025-06-18` removed JSON-RPC batches and added structured tool results, so both have the same shapes for tools, and an older one would bring batches back. A tool error reaches the model, which can correct itself, while a protocol error usually stops at the client. The text block is what a model reads, and serialising the same JSON in it as well would double the tokens for nothing.

## Check

No gate of its own. The unit tests of `soroe-mcp` and the sessions played against `soroe mcp` in `crates/soroe-cli/tests/mcp.rs` hold the behaviour, and they run with every other test. Nothing checks that a new tool is read-only. D-0038 adds two tools that write, so the four reading tools are the ones that are read-only.
