---
id: agents-symlink
title: CLAUDE.md is a symlink to AGENTS.md
enforces: [D-0018]
command: test "$(readlink CLAUDE.md)" = AGENTS.md
proven: 2026-12-20
---

# agents-symlink

## What it checks

`CLAUDE.md` is a symbolic link whose target is `AGENTS.md`, so both names give the same instructions.

## Proof

On 2026-12-20, the link was replaced by a copy of `AGENTS.md`. The command exited with 1 and printed nothing. Seen on a local run: the CI job has not been seen failing yet.
