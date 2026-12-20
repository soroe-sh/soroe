---
id: D-0003
title: "What must always happen is a check, not a skill"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0003: What must always happen is a check, not a skill

## Decision

A rule that must hold every time is enforced by a deterministic check in CI. A skill or a line of prose may help an agent pass the check. It never replaces the check.

## Why

A skill is used only if the model decides to call it, and nobody sees when it does not. A check runs every time, for every harness and every person.

## Check

None that blocks. `soroe check` lists the decisions in force that no gate enforces, so the gap is visible.
