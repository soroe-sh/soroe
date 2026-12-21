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

Each value type of the domain says why it refuses a text: `TextLine`, `ScopeId`, `DecisionId`, `TicketId` and `TicketStatus` implement `TryFrom<&str>`, and their refusals (`NotOneLine`, `IdRefusal`, `UnknownStatus`) carry the sentence that says what is accepted. The command line and the tools both use them. The name of the field belongs to the surface: a text that is not one line is refused as "`--title` needs one line of text" at the command line and as "`title` needs one line of text" by a tool. The sentence that says why a ticket was not written is the `Display` of `TicketNotWritten`, in the application.

The two surfaces read the same values in the same way, with one difference that belongs to the syntax of the command line. `--decisions` and `--after` take ids separated by commas, so the command line splits a value on commas and drops the spaces next to a comma. It trims nothing else: `--decisions " D-0009"` is refused as the tool refuses `[" D-0009"]`, and `--scope " cross-cutting"` is refused as the tool refuses it. The tools take lists as JSON arrays and drop nothing. A text, such as a title or a goal, loses the spaces around it on both surfaces, because that is the rule of `TextLine`.

Two writers may open a ticket at the same time, for instance several agents that share one working tree. The number is a claim that only one of them wins. `open_ticket` in the application reads the knowledge, lets the domain choose the next number, and asks the writer to create the file. The writer refuses with `NumberTaken` when a file already holds that number, whatever its short title. The use case then reads the knowledge again, lets the domain choose again, and tries again, at most 16 times, after which it reports that nothing was written. The adapter only refuses: it never chooses a number. In the knowledge files, the check that no file holds the number and the writing of the file are one step, held under a lock of the operating system, which the system releases when the process ends, also when it dies. On Unix the lock is taken on the directory `docs/tickets` itself, so no file is added. Elsewhere, where the standard library cannot lock a directory, it is taken on a file in the temporary directory of the system, named after the path of `docs/tickets`. A ticket file is written in a hidden directory inside `docs/tickets` and then renamed into place, so a reader never sees half a file, and the hidden directory is removed before the lock is let go. `change_ticket_status` reads, edits and writes back under the same lock.

The tools describe in their schema what they accept, as far as JSON Schema 2020-12 expresses it: a pattern for one line of text, for a goal, condition or reason that does not start with `#`, for a title with at least one ASCII letter or digit that does not need double quotes while it holds `"` or `\`, for ids and for the scope, and a condition on `status` that asks for a `reason` with `abandoned` and refuses one with any other status. A schema never refuses what the tool accepts, and the tool stays the judge of what a schema cannot know, such as a scope or a decision that does not exist.

The server's `instructions` say that tickets are opened and moved with `open_ticket` and `change_ticket_status` and never by editing files, when the server holds these two tools. A server built with the reading tools only does not say it.

The tools say what they are in their annotations. Both set `readOnlyHint` to false and `openWorldHint` to false, because they change files of the repository and nothing outside it. `open_ticket` sets `destructiveHint` to false, because it only adds a file, and `idempotentHint` to false, because each call takes the next number. `change_ticket_status` sets `destructiveHint` to true, because it replaces the status that was there, and `idempotentHint` to true, because setting the same status again writes nothing. The server sends `destructiveHint` and `idempotentHint` for a tool that writes only, since they mean nothing for a tool that reads. `soroe mcp` always offers the tools that write: it has no option for a read-only server. The library keeps `Toolbox::reading` for one.

This adds to D-0037 and does not replace it: the protocol, the two eras and the way results are shaped stay as D-0037 says. Only its words "read-only for now" are no longer true.

## Why

An agent that works through MCP should not edit the front matter of a ticket itself, and should meet the rules that a person meets at the command line (D-0009, D-0029, D-0033). One path to the files keeps the rules in one place, and one sentence per refusal lets an agent correct itself, as a tool error does for the tools that read. A client may ask a person before it runs a tool that is not read-only, and the hints are what lets it tell a tool that adds a file from one that changes it. A server with no read-only option is the simplest thing for a harness to register, and soroe does not host code or run agents, so the files it writes are the ones a person would write with the command line.

## Check

The unit tests of the two tools and the sessions in `crates/soroe-cli/tests/mcp.rs` run each refusal, and show that the file a tool writes is byte for byte the file `soroe ticket new` and `soroe ticket status` write for the same input, apart from the `date` line, and that what they write passes `check_knowledge`. Two tests in `crates/soroe-cli/tests/mcp.rs` feed a table of arguments through a hand evaluation of each schema and through the tool, and fail when a schema refuses what the tool accepts. `crates/soroe-cli/tests/tickets_at_once.rs` starts several `soroe ticket new` and `soroe ticket status` processes at once on one directory and checks that every ticket has its own number, that no number is skipped and that `soroe check` passes. The lock on a system other than Unix is not tested. The gate `layering` keeps `soroe-mcp` from naming an adapter. Nothing checks that a new tool sets its hints to what is true.
