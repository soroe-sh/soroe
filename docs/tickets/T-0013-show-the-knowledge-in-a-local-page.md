---
id: T-0013
title: Show the knowledge in a local page
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0009, D-0010, D-0022]
after: [T-0010]
---

# T-0013: Show the knowledge in a local page

## Goal

People should see the board, the decisions, the gates and the scopes without reading files. Serve a read-only page on the local machine from the same core, with nothing stored beside git.

## Done when

- One command serves a page on the local machine only, and prints its address.
- The page shows the board, the decisions with their status and gates, the gates with their proofs and the scopes with their owners.
- The navigation sits on the left and can be collapsed.
- The page reads through the core and writes nothing.
