---
id: T-0006
title: Show which checks of a project have never failed
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0005, D-0022]
after: [T-0005]
---

# T-0006: Show which checks of a project have never failed

## Goal

The gate proof gesture. `soroe gates` already does it for this repository, where every gate is registered by hand. Make it useful on a project that has never heard of soroe: find its checks and say which ones have no recorded failure.

## Done when

- On a repository with a CI workflow and no soroe files, one command lists its checks and marks the ones never seen failing.
- It says how to record a proof for one of them.
- It runs with no server and no configuration.
