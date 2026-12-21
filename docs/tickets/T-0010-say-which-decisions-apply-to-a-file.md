---
id: T-0010
title: Say which decisions apply to a file
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0011, D-0034]
---

# T-0010: Say which decisions apply to a file

## Goal

A scope names the paths where it applies, and nothing uses that yet. Given one or more files, say which scopes they belong to and which decisions are in force there, so that an agent or a person gets the rules of the place where they work without searching.

## Done when

- One command takes paths and lists the scopes they belong to and the decisions in force for them, inherited scopes included.
- The pattern syntax of a scope is documented, and the check refuses a pattern that cannot be read.
- A path that belongs to no scope is reported as such.
