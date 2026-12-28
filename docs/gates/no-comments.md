---
id: no-comments
title: The code carries no comments
enforces: [D-0023]
command: cargo test --locked --package soroe-core --test comments
proven: 2026-12-20
---

# no-comments

## What it checks

No Rust file holds a line comment, a block comment or a documentation comment, and no TOML file, YAML file, `CODEOWNERS` or `.gitignore` holds a `#` comment. Text inside a string or a character literal is not taken for a comment, and the same run proves that on examples.

## Proof

On 2026-12-20, a documentation comment was added to `crates/soroe-core/src/lib.rs`. The command exited with 101 and printed `crates/soroe-core/src/lib.rs:6`. Then a `#` comment was added as the first line of `Cargo.toml`. The command exited with 101 and printed `Cargo.toml:1`. Seen on a local run: the CI job has not been seen failing yet.
