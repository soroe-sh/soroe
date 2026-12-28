---
id: licensed-crates
title: Every crate declares the MIT licence
enforces: [D-0047]
command: grep -qx 'license = "MIT"' Cargo.toml && test -s LICENSE && test -z "$(grep -L -x 'license.workspace = true' crates/*/Cargo.toml)"
proven: 2026-12-21
---

# licensed-crates

## What it checks

The workspace names the MIT licence, the file `LICENSE` is at the root and is not empty, and the manifest of every crate under `crates/` takes its licence from the workspace.

## Proof

On 2026-12-21, the line `license.workspace = true` was taken out of `crates/soroe-core/Cargo.toml`. The command exited with 1. Then `LICENSE` was moved away, then left empty, and the licence of the workspace was changed to `Apache-2.0`: the command exited with 1 each time, and with 0 once each was put back. Seen on a local run: the CI job has not been seen failing yet.
