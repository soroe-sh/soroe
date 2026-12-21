---
id: D-0010
title: "Without the database, everything rebuilds from git"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0010: Without the database, everything rebuilds from git

## Decision

Git is the only durable storage. Any database beside it (SQLite, Postgres) is an index derived from git. It can be deleted and rebuilt at any time.

## Why

There is no proprietary store to host or back up: a backup is a clone. The knowledge stays readable and auditable without the tool.

## Check

None yet: no projection exists. Candidate: rebuild the projection, compare, fail if they differ.
