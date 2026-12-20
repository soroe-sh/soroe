---
id: agents-only
title: No CLAUDE.md beside AGENTS.md
enforces: [D-0024]
command: test -z "$(git ls-files '*CLAUDE.md')"
proven: 2026-12-20
---

# agents-only

## What it checks

Git tracks no file or link named `CLAUDE.md`, at the root or in any subdirectory.

## Proof

On 2026-12-20, a copy of `AGENTS.md` was added and staged as `CLAUDE.md`. The command exited with 1. Then a link named `crates/CLAUDE.md` was added and staged. The command exited with 1 again. Before that, with the old link still tracked, it also exited with 1. Seen on a local run: the CI job has not been seen failing yet.
