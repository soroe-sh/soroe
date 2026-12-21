---
id: knowledge-check
title: The knowledge files hold together
enforces: [D-0008, D-0011, D-0012, D-0016, D-0017]
command: cargo run --quiet --locked --package soroe-cli -- check
proven: 2026-12-21
---

# knowledge-check

## What it checks

Every decision, scope, gate and ticket of this repository is well formed, and every link between them points at something that exists and is still in force.

## Proof

On 2026-12-20, the scope of D-0001 was changed to `billing`, which does not exist. The command exited with 1 and printed ``docs/decisions/D-0001-govern-do-not-host.md:5: `billing` is not a scope``. On 2026-12-21, the ticket T-0005 was made to come after `T-0042`, which does not exist. The command exited with 1 and printed ``docs/tickets/T-0005-decide-which-entry-gesture-ships-first.md:8: it comes after `T-0042`, which does not exist``. Seen on a local run: the CI job has not been seen failing yet.
