---
id: T-0007
title: Show what Claude Code really loaded
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0022]
after: [T-0005]
---

# T-0007: Show what Claude Code really loaded

## Goal

The delivery canary gesture, for one harness first. A rule or a skill can fail to load without any error. Show what a session really received, against what the repository meant to give it.

## Done when

- One command reports, for a Claude Code session in a repository, which instruction files, rules and skills were loaded and which were lost.
- A deliberately broken skill file is reported as lost.
- It runs with no server and no configuration.
