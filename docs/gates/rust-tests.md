---
id: rust-tests
title: The tests pass
enforces: [D-0016, D-0017]
command: cargo test --workspace --locked
proven: 2026-12-20
---

# rust-tests

## What it checks

The front matter parser and the knowledge check refuse each violation they claim to refuse, this repository's own knowledge is clean, and every gate registered here is a CI step with the same command.

## Proof

On 2026-12-20, the rule that refuses a plain value holding `: ` was removed from `crates/soroe-core/src/frontmatter.rs`. The command exited with 101 and the test `refuses_a_plain_value_that_holds_a_colon_and_a_space` failed. Seen on a local run: the CI job has not been seen failing yet.
