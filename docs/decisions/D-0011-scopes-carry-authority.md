---
id: D-0011
title: Scopes carry authority
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0011: Scopes carry authority

## Decision

Every piece of knowledge belongs to one scope. The scope says who validates it (its owners) and where it applies (its paths), which also says who receives it. A scope may inherit from another. Departing from an inherited decision takes an explicit decision in the narrower scope, never a silent overwrite. Knowledge with no clear scope goes to `cross-cutting`.

## Why

Who may promote a decision depends on the area it covers. A scope tied to paths can be verified deterministically, and it lets the right context be pushed to an agent from the files it touches.

## Check

The gate `knowledge-check` refuses a decision whose scope does not exist, a scope without owners or paths, and a path pattern that cannot be read. `soroe context` lists the scopes and the decisions in force for a path. That the person who merged a change is an owner is left to the forge, through `.github/CODEOWNERS`.
