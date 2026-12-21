---
id: D-0048
title: "The present is code and tests, decisions say why, the rest is history"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0048: The present is code and tests, decisions say why, the rest is history

## Decision

Everything a project keeps is of one of three kinds, and each kind ages in its own way.

- **The present** is the code and its tests. The tests are the specification and the code is the implementation. A document that describes the present is generated from them and is never written by hand.
- **The why** is the decisions: why this option and not another, who decides, what is intended and not built yet. They are the only statements about the present that a person or an agent writes by hand. Each one names the check that is its specification, or says that it has none, and they stay few.
- **History** is everything else: a discussion, a whiteboard, a brainstorm, a mind map, a presentation, a thread, the reasoning of an agent. It carries its day and is not edited afterwards. It says what was thought that day and claims nothing about now.

A statement about the present that no check proves is tied to the code it speaks of, so that a change there flags it, or carries a day after which it is shown as unverified.

## Why

Information ages, and the more a project keeps in one place, the more there is to age. Only a statement about the present can go stale: history stays true as what was said that day, and code and tests cannot disagree with themselves for long, since the tests run. Hand-written statements about the present are therefore the one thing to keep small and to prove.

Tests say what the system does. They do not say why, which options were rejected, who decides or what comes next, so the decisions cannot be generated and remain.

The same reasoning already removed comments from the code (D-0023): a comment is a statement about the present that nothing forces to follow the code. A decision with no check is the same thing at the scale of the repository, which is why `soroe check` lists them (D-0003).

On 2026-12-21 an owner of the cross-cutting scope stated that code and tests are the single source of truth of the present, that documents about the present are generated from them, and that information ages badly, which soroe is there to fight. The three kinds were worded by an agent and the owner agreed to them.

## Check

None yet, and this repository does not follow the rule yet: `docs/architecture.md` and the reference of the commands in `docs/README.md` describe the present and are written by hand. T-0023 generates them, T-0024 sorts the other documents into the three kinds, and T-0025 ties a decision to the code it speaks of.
