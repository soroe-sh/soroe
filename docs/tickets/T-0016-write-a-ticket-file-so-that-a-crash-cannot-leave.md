---
id: T-0016
title: Write a ticket file so that a crash cannot leave it empty
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0012, D-0033, D-0038]
after: [T-0012]
---

# T-0016: Write a ticket file so that a crash cannot leave it empty

## Goal

A writer killed in the few milliseconds of a write can leave an empty ticket file, and every write is then refused until a person restores or deletes it. Make a ticket file appear whole or not at all.

## Done when

- A status change and a new ticket are written so that a kill at any moment leaves the old file or the new one, never an empty or cut one.
- File permissions are kept, a symlinked ticket file is written through, and an existing file is never overwritten by a new ticket.
- Nothing is left in the repository after a crash that git status would show, or soroe check says what to remove.
- A test kills writers at many moments and finds no damaged file.
