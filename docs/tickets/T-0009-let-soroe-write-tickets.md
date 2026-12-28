---
id: T-0009
title: Let soroe write tickets
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0009, D-0012]
---

# T-0009: Let soroe write tickets

## Goal

soroe reads tickets and checks them, and people write them by hand. Let it create a ticket and change its status, through the same core as every other write, so that an agent does not have to edit front matter itself.

## Done when

- One command creates a ticket with the next free number and a valid file.
- One command changes the status of a ticket, and refuses `abandoned` without a reason.
- Both go through the core, and what they write passes `soroe check`.
