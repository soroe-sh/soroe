---
id: D-0029
title: Tickets are Markdown files that soroe reads and writes
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
replaces: [D-0012]
---

# D-0029: Tickets are Markdown files that soroe reads and writes

## Decision

Three kinds of data live in three places in git.

- Validated knowledge (decisions, scopes, gates, rules, skills) lives in files in the repository and changes through merge requests, with the code it governs.
- Tickets live in files too, one Markdown file per ticket under `docs/tickets`, with the same strict front matter as the knowledge files. soroe reads them today. It will also write them: creating a ticket or changing its status goes through the same core as every other write. A person can still read and edit a ticket with no tool at all.
- The journal (events and conversation threads) will live on dedicated refs outside the code branches, append-only, with one ref per writer. Reading the journal is taking the union of those refs.

The history of a ticket is the git history of its file.

Once accepted, this replaces D-0012, which placed tickets in the journal. Until an owner rules, the two disagree on tickets and this one is applied.

## Why

A ticket in a file is readable on any forge, in any editor and by any agent, with nothing installed. It is reviewed like the rest, and it can change in the same merge request as the work that closes it.

The cost is known. The status of a ticket changes on a branch, so two branches can disagree until they merge, and the board on the main branch lags behind work in progress. That is acceptable while few people write at once. Other trackers that keep tickets in git files have moved away from them when many writers arrived, and the same question will come back here.

Events and conversations stay on dedicated refs because they are appended continuously by many writers, which files on code branches handle badly.

## Check

The gate `knowledge-check` checks the format of every ticket and its links. `soroe ticket new` and `soroe ticket status` write tickets through `soroe-core`, and their tests show that what they write passes the check. The MCP tools `open_ticket` and `change_ticket_status` call the same use cases (D-0038), and their sessions show that they write the same bytes. No gate shows that an agent used them rather than editing a ticket by hand.
