---
id: T-0018
title: Close the ways around the amended-decisions gate
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0042, D-0005]
---

# T-0018: Close the ways around the amended-decisions gate

## Goal

A second review of the gate `amended-decisions` found four ways for an author to change a rule of the main branch, or to drop one, and still pass. None is closed, and the gate file lists them as known limits.

## Done when

- An amendment is refused when a gate that enforced the decision on the main branch or at the base is deleted or no longer lists it, and the command never says that gates are proven again when the decision has none.
- A gate that keeps its proof under another id is not taken for a new gate.
- A decision that is on the main branch and absent at the head is refused whatever the base is.
- Every form that a forge renders as a level-2 heading is read as one: a leading space, closing hashes, a tab after the hashes and an underlined line.
- Each refusal is proven in the gate file with the violation that was injected.
