---
id: T-0025
title: Flag a decision when the code it speaks of changes
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0048, D-0003]
---

# T-0025: Flag a decision when the code it speaks of changes

## Goal

A decision that no gate enforces is a statement about the present that nothing proves. Tie it to the code it speaks of, or give it a day after which it is shown as unverified, so that ageing is found by a check and not by a reader.

## Done when

- soroe check refuses a decision, a gate or a ticket that names a file that does not exist.
- A decision can name the paths it speaks of, and a change to them without the decision is reported.
- A decision with no gate and no path carries a day of review, and is shown as unverified after it.
- The owner has ruled on what reported means: a warning, or a refused pull request.
