---
id: D-0027
title: The core has layers and dependencies point inward
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0027: The core has layers and dependencies point inward

## Decision

`soroe-core` has three layers, each a module.

- `domain` holds the model and its rules. It depends on nothing else, and it does no input or output: no file system, no path, no process, no network.
- `application` holds the use cases and the ports they need, as traits. It depends on the domain only.
- `infrastructure` holds the adapters that implement the ports, such as the knowledge files. It may depend on both.

A surface such as `soroe-cli` calls the application. It names the infrastructure in one place only, its composition root, where it chooses the adapters.

## Why

This is how D-0026 becomes checkable. With the dependencies pointing inward, a rule about decisions can be read and tested without a disk, and a second surface or a second storage plugs in without touching the rules. It also keeps D-0009 honest: every surface goes through the same use cases.

## Check

The gate `layering`.
