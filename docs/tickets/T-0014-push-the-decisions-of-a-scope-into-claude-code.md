---
id: T-0014
title: Push the decisions of a scope into Claude Code
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0028, D-0034]
after: [T-0010]
---

# T-0014: Push the decisions of a scope into Claude Code

## Goal

A decision should reach an agent at the moment it touches a file, without the agent searching for it. Use the hooks of one harness first to push the decisions in force for the file being edited.

## Done when

- One command installs the hook for Claude Code in a repository, and says what it wrote.
- When the agent edits a file, it receives the decisions in force for that file once per session.
- The hook format was checked against the current documentation of the harness, and the source is cited.
- A hook that fails never blocks the agent.
