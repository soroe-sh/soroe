---
id: D-0026
title: "Code follows domain-driven design, then SOLID, then design patterns"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0026: Code follows domain-driven design, then SOLID, then design patterns

## Decision

The code is written with craftsmanship, and the principles apply in this order.

1. Domain-driven design. The code speaks the language of `docs/glossary.md`. The domain is modelled first, as value objects, entities and aggregates that cannot hold an invalid state, and it knows nothing of files, networks or user interfaces.
2. SOLID. One reason to change per module, behaviour extended by adding rather than editing, small interfaces, and dependencies that point at abstractions owned by the code that uses them.
3. Design patterns. A known pattern is used when a problem calls for it, and the code names it in its own vocabulary. A pattern is never added for its own sake.

When two of them pull apart, the earlier one wins.

## Why

soroe exists to keep decisions and code aligned, so its own code has to show where each rule lives. A domain that is free of input and output can be tested in memory and reused by every surface. The order matters because a pattern applied before the domain is understood only moves the confusion around.

## Check

Mostly review: no tool can tell whether a model is good. The part that can be checked is the direction of the dependencies, which D-0027 states and the gate `layering` enforces.
