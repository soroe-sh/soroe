---
id: D-0031
title: A pull request opened by a dependency bot needs no intent record
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0031: A pull request opened by a dependency bot needs no intent record

## Decision

A pull request opened by a dependency bot, today `dependabot[bot]`, passes the intent check without a record. Every other pull request carries the record that D-0021 asks for. A person who opens a pull request that only bumps a dependency by hand fills in the template like anyone else.

## Why

A bot cannot fill in the template: it writes its own description and cannot say which decisions applied or what it chose alone. Its pull requests only move version pins, and every other gate still runs on them, so a bump that breaks the build, the format or the layering is refused as usual. Asking the bot for a record would block the updates that D-0025 wants, or push the team to fill in empty sections by hand, which makes the record worthless.

## Check

The gate `intent-record`. Its step in `.github/workflows/gates.yml` has an `if:` that skips the bot, and it reads the login of the author of the pull request, not the actor of the event, because the actor changes when someone else re-runs or edits the pull request.
