---
id: T-0027
title: Keep the session that a commit names
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0012, D-0041, D-0048]
---

# T-0027: Keep the session that a commit names

## Goal

The Soroe-Session trailer names a session whose transcript lives on the machine, where the harness deletes it after a while, so the trailer ends up pointing at nothing. Copy the session as text to the private store D-0012 names, at the commit or when a thread closes, and record its hash.

## Done when

- The owner has chosen the store: a separate private repository, or another place.
- A session named by a commit is copied there as text, and its hash is recorded where the commit can be matched to it.
- The copy is made by one adapter per harness, Claude Code first, and a harness with no adapter is reported and not ignored.
- Nothing of a transcript enters the repository that holds the code.
