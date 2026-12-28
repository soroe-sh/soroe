---
id: T-0008
title: Refuse a pull request with no intent record
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0021, D-0028]
---

# T-0008: Refuse a pull request with no intent record

## Goal

Every pull request must carry its intent record, and today only the template asks for it. Add the check that D-0021 and D-0028 describe, at the level of the pull request so that it survives a squash.

## Done when

- A CI check fails when the description of a pull request lacks a section of the intent record.
- A pull request opened by a bot has a stated way to pass.
- The gate is registered with the violation it was seen failing on.
