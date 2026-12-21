---
id: knowledge-check
title: The knowledge files hold together
enforces: [D-0008, D-0011, D-0016, D-0017, D-0029, D-0035]
command: cargo run --quiet --locked --package soroe-cli -- check
proven: 2026-12-21
---

# knowledge-check

## What it checks

Every decision, scope, gate and ticket of this repository is well formed, every path pattern of a scope can be read, and every link between them points at something that exists and is still in force.

## Proof

On 2026-12-20, the scope of D-0001 was changed to `billing`, which does not exist. The command exited with 1 and printed ``docs/decisions/D-0001-govern-do-not-host.md:5: `billing` is not a scope``. On 2026-12-21, the ticket T-0005 was made to come after `T-0042`, which does not exist. The command exited with 1 and printed ``docs/tickets/T-0005-decide-which-entry-gesture-ships-first.md:8: it comes after `T-0042`, which does not exist``. On 2026-12-21, the pattern `crates/?/src` was added to the `paths` of the scope `cross-cutting` in a copy of `docs/`. The command, run with `--root` on that copy, exited with 1 and printed ``docs/scopes/cross-cutting.md:5: `crates/?/src` is not a path pattern: `?` is not allowed; a pattern is segments separated by `/`, where `*` stands for any characters inside one segment and a whole `**` segment for any number of segments``. Seen on a local run: the CI job has not been seen failing yet.
