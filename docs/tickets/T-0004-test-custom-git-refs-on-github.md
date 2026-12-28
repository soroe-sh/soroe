---
id: T-0004
title: Test custom git refs on GitHub
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0012]
---

# T-0004: Test custom git refs on GitHub

## Goal

The journal is planned on dedicated refs outside the code branches. Check how a forge treats them before anything is built on that, on a repository that uses the SHA-256 object format like this one.

## Done when

- A ref outside `refs/heads` and `refs/tags` is pushed to a GitHub repository and fetched from a fresh clone.
- It is written down who can see it, in the interface and through the API, and whether it is ever collected.
- The matching open question is answered by a decision or removed.
