---
id: D-0022
title: The entry gestures ship before the core
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0022: The entry gestures ship before the core

## Decision

The roadmap has six steps, in this order: entry gestures, core, memory and decisions, threads and tickets, server mode, execution. The first step ships the delivery canary and the gate proof in the CLI alone, before the journal exists. Misalignment incidents are logged in this repository as they happen, with no fixed duration and no outside project, and what they show may change the order.

## Why

The first use must justify the install on its own. A journal, a projection and a server are infrastructure, and none of them shows a user a problem they did not know they had. The two gestures do, and they need none of that infrastructure.

## Check

None. The order of work is a matter for review, not for a gate. The details are in `docs/roadmap.md`.
