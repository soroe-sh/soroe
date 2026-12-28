---
id: D-0008
title: Every piece of knowledge keeps its origin
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0008: Every piece of knowledge keeps its origin

## Decision

Every decision records where it comes from: `stated` by a person, `observed` in practice, or `inferred` by an agent. An inferred decision stays `proposed` until an owner of its scope rules on it.

## Why

A rule deduced from code encodes accidents, and an agent's guess written as a rule looks exactly like a team decision. The origin is what tells them apart later.

## Check

The gate `knowledge-check` refuses a decision without a valid `origin`. That an inferred decision was ruled on by an owner is not checked here: the merge review is that ruling.
