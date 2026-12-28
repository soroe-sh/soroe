---
id: rust-clippy
title: Rust code is lint-clean and does not panic
enforces: [D-0019]
command: cargo clippy --workspace --all-targets --locked -- -D warnings
proven: 2026-12-20
---

# rust-clippy

## What it checks

Clippy reports nothing on any target, with warnings denied. The workspace lints also deny `unsafe`, and `unwrap`, `expect` and `panic!` outside tests.

## Proof

On 2026-12-20, a function that calls `unwrap` on an `Option` was added to `crates/soroe-core/src/lib.rs`. The command exited with 101 and printed ``used `unwrap()` on an `Option` value`` with the line. The same day, without any injection, it refused the `unwrap` calls in the helpers of the integration tests, which now carry an explicit `allow`. Seen on a local run: the CI job has not been seen failing yet.
