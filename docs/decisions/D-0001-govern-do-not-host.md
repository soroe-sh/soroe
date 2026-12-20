---
id: D-0001
title: "Govern, do not host"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0001: Govern, do not host

## Decision

soroe owns three things: the journal of events, the scopes and the integrity rules. It does not replace git, the forge or the agent harnesses. They stay in place and soroe plugs into them.

## Why

Being responsible for the integrity of a project does not require owning its storage. A product that asks a team to migrate everything is not adopted, and one that plugs into what exists can be. Rebuilding a forge would take years and add nothing.

## Check

None yet. The review question for every feature: does it store something that git or the forge already stores?
