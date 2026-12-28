---
id: D-0002
title: "Govern, do not execute"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0002: Govern, do not execute

## Decision

soroe has no agent harness of its own. The existing harnesses (Claude Code, Codex, OpenCode, Cursor and others) run the agents. When soroe schedules a run, it starts one of them in headless mode.

## Why

Running and orchestrating agents is where competition is strongest and where soroe adds nothing. Without a harness of its own soroe is neutral, so "plug in the one you use" is credible.

## Check

None yet. The review question for every feature: does it serve governing, or running agents?
