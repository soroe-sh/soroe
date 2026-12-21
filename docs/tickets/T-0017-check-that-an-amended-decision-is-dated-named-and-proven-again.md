---
id: T-0017
title: "Check that an amended decision is dated, named and proven again"
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0042, D-0005, D-0021]
---

# T-0017: Check that an amended decision is dated, named and proven again

## Goal

A decision is amended in place. Three guards keep an amendment from passing unseen, and none of them is checked yet.

## Done when

- A decision may carry an `amended` key that holds a day, and `soroe check` refuses one that is earlier than its `date`.
- `soroe check` refuses a gate whose `proven` date is earlier than the `amended` date of a decision it enforces.
- `soroe intent` knows a "Decisions amended" heading, and the pull request template has it.
- A pull request that changes the `## Decision` section of a decision already on the main branch is refused unless the decision's `amended` key is the day of the change and the description names it.
- Each new refusal is registered in a gate with the violation that proved it.
