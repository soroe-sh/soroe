---
id: rust-fmt
title: Rust code is formatted
enforces: [D-0019]
command: cargo fmt --all --check
proven: 2026-12-20
---

# rust-fmt

## What it checks

Every Rust file of the workspace is formatted the way rustfmt formats it.

## Proof

On 2026-12-20, the line `pub fn unformatted( ) -> u8 {1}` was added to `crates/soroe-core/src/lib.rs`. The command exited with 1 and printed the diff that would format it. Seen on a local run: the CI job has not been seen failing yet.
