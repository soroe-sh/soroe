---
id: D-0021
title: Every pull request carries an intent record
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0021: Every pull request carries an intent record

## Decision

Each pull request states its intent: the problem, the decisions applied, the options discarded and why, the choices the author made alone that an owner should confirm, and the gates run. The template is `.github/pull_request_template.md`. The record is attached to the pull request, not to its commits, so it survives a squash.

## Why

The quality of a git history depends on each person, and a squash loses what was there. A session transcript is not the intent: it is long, noisy and personal. The intent record is the distilled part worth keeping.

## Check

None yet. Candidate: a CI check that the description has each section.
