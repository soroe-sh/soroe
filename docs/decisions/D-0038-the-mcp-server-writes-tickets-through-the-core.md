---
id: D-0038
title: The MCP server writes tickets through the same use cases as the command line
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0038: The MCP server writes tickets through the same use cases as the command line

## Decision

`soroe mcp` offers two tools that write, beside the four that read (D-0037): `open_ticket` and `change_ticket_status`. Each one calls the use case of `soroe-core` that `soroe ticket new` and `soroe ticket status` call, with the same adapters, chosen in `main.rs`: `open_ticket` and `change_ticket_status` in the application, the knowledge files as source and writer, and the system clock. A tool decides nothing that a use case decides. What a tool refuses comes back as a tool result marked as an error, with the sentence of the rule that the command line prints, and nothing is written. An argument that is not of the right type, a missing one, an id that is badly formed or a status that does not exist is also a tool error, with a message that says what is accepted.

The conversion of raw text into `TextLine`, ids and `TicketStatus`, with the sentence that says what is accepted, lives once, in the domain (`ticket_input`), and the command line and the tools both use it. The sentence that says why a ticket was not written is the `Display` of `TicketNotWritten`, in the application.

The tools say what they are in their annotations. Both set `readOnlyHint` to false and `openWorldHint` to false, because they change files of the repository and nothing outside it. `open_ticket` sets `destructiveHint` to false, because it only adds a file, and `idempotentHint` to false, because each call takes the next number. `change_ticket_status` sets `destructiveHint` to true, because it replaces the status that was there, and `idempotentHint` to true, because setting the same status again writes nothing. The server sends `destructiveHint` and `idempotentHint` for a tool that writes only, since they mean nothing for a tool that reads. `soroe mcp` always offers the tools that write: it has no option for a read-only server. The library keeps `Toolbox::reading` for one.

This adds to D-0037 and does not replace it: the protocol, the two eras and the way results are shaped stay as D-0037 says. Only its words "read-only for now" are no longer true.

## Why

An agent that works through MCP should not edit the front matter of a ticket itself, and should meet the rules that a person meets at the command line (D-0009, D-0029, D-0033). One path to the files keeps the rules in one place, and one sentence per refusal lets an agent correct itself, as a tool error does for the tools that read. A client may ask a person before it runs a tool that is not read-only, and the hints are what lets it tell a tool that adds a file from one that changes it. A server with no read-only option is the simplest thing for a harness to register, and soroe does not host code or run agents, so the files it writes are the ones a person would write with the command line.

## Check

The unit tests of the two tools and the sessions in `crates/soroe-cli/tests/mcp.rs` run each refusal, and show that the file a tool writes is byte for byte the file `soroe ticket new` and `soroe ticket status` write for the same input, and that what they write passes `check_knowledge`. The gate `layering` keeps `soroe-mcp` from naming an adapter. Nothing checks that a new tool sets its hints to what is true.
