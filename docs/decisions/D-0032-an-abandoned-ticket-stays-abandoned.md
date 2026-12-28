---
id: D-0032
title: An abandoned ticket stays abandoned
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0032: An abandoned ticket stays abandoned

## Decision

soroe refuses to move a ticket out of `abandoned`. To take the work up again, open a new ticket. An abandoned ticket may be given one more reason, which joins its `## Why abandoned` section. A reason that the section already holds is not added again.

## Why

An abandoned ticket keeps the option that was discarded and why, so that nobody takes it up again without new facts. Reopening it would bury that reason under a status that says the opposite. A rejected decision works the same way: it stays, and a new decision is written when the facts change.

## Check

`soroe ticket status` refuses the change, and its tests show it. No gate checks it: a person can still edit a ticket by hand.
