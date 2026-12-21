---
id: T-0015
title: Link each commit to its session with a trailer
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0028, D-0034]
after: [T-0014]
---

# T-0015: Link each commit to its session with a trailer

## Goal

D-0028 says that capture is local and that a commit carries a trailer naming the session that made it. Install the git hook that adds it.

## Done when

- One command installs a git hook that adds the trailer to the commit message when a session is known.
- A commit made with no session is not blocked and carries no trailer.
- An existing hook of the repository is kept.
