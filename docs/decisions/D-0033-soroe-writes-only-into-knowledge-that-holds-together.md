---
id: D-0033
title: soroe writes only into knowledge that holds together
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0033: soroe writes only into knowledge that holds together

## Decision

Before it writes anything, soroe checks the knowledge it writes into. When `soroe check` would report a problem, the write is refused, the problems are printed, and nothing is written.

## Why

A file that cannot be read may hold a number that is taken or a ticket that is linked to. Writing past it could reuse a number or confirm a link that the check would reject. Refusing keeps every write as sound as the check, at the cost of fixing the problems first.

## Check

`soroe ticket new` and `soroe ticket status` refuse to write, and their tests show it. No gate checks it.
