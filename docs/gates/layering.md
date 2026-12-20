---
id: layering
title: Dependencies point inward
enforces: [D-0027]
command: cargo test --locked --package soroe-core --test architecture
proven: 2026-12-20
---

# layering

## What it checks

No file of the domain names the application, the infrastructure, a path or any input and output of the standard library. No file of the application names the infrastructure or any input and output. In `soroe-cli`, only `main.rs` names the infrastructure. A grouped import such as `std::{fmt, fs}` is refused in those places, so that it cannot hide a forbidden name.

## Proof

On 2026-12-20, `use std::fs;` was added to `crates/soroe-core/src/domain/day.rs`. The command exited with 101 and printed `crates/soroe-core/src/domain/day.rs, line 1: std::fs`. Then `use crate::infrastructure::KnowledgeFiles;` was added to `crates/soroe-core/src/application/check.rs`, and `use soroe_core::infrastructure::KnowledgeFiles;` to `crates/soroe-cli/src/presentation.rs`. The command exited with 101 each time and named the file and the line. Seen on a local run: the CI job has not been seen failing yet.
