---
id: D-0012
title: "Knowledge and ticket text in files, the journal on dedicated git refs"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0012: Knowledge and ticket text in files, the journal on dedicated git refs

## Decision

What soroe keeps in git is split by its nature.

- Validated knowledge (decisions, scopes, gates, rules, skills) lives in files in the repository and changes through merge requests, with the code it governs.
- The text of a ticket, its goal and what done means, lives in a file too: one Markdown file per ticket under `docs/tickets`, with the same strict front matter as the knowledge files. soroe reads and writes it through the same core as every other write, and a person can read and edit it with no tool at all.
- The journal lives on dedicated refs outside the code branches, append-only, with one ref per writer. It holds the events, the messages and threads of a conversation, and the state of a ticket: its status and who holds it. Reading the journal is taking the union of those refs.
- A raw session transcript is not stored in the repository that holds the code. The commit carries a reference to the session, the journal keeps the intent record, and the transcript stays on the machine or goes to a separate private repository.

Until the journal exists, the status of a ticket is a key of its file.

## Why

A decision should change in the same merge request as the code it governs, and the review is the promotion mechanism. The text of a ticket is a specification of the same kind: it is reviewed, it is readable on any forge and in any editor, and it changes rarely.

State is different. On a code branch it forks with the branch: a ticket taken on one branch looks free on every other until a merge, so two agents can take the same one. Messages and events are appended continuously by many writers, which files on code branches turn into text conflicts. The tools that keep issues in git for many writers keep them on dedicated refs for those reasons, and a default clone does not fetch such refs, so the code stays light to clone.

Transcripts are large, they can hold secrets, and git does not forget what was pushed. In a public repository they would be public.

On 2026-12-21 an owner of the cross-cutting scope chose this split between three options worded by an agent. The decision first placed tickets wholly in the journal, and the files were built before that ruling.

## Check

The gate `knowledge-check` checks the format of every ticket and its links. `soroe ticket new` and `soroe ticket status` write tickets through `soroe-core`, and their tests show that what they write passes the check. The MCP tools `open_ticket` and `change_ticket_status` call the same use cases (D-0038), and their sessions show that they write the same bytes. No gate shows that an agent used them rather than editing a ticket by hand. The journal is not built, and nothing checks where a transcript goes. Still open: how forges treat custom refs (T-0004). If concurrency becomes a measured problem, another adapter plugs in behind the journal port.
