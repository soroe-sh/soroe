---
id: layering
title: Dependencies point inward
enforces: [D-0009, D-0027, D-0036]
command: cargo test --locked --package soroe-core --test architecture
proven: 2026-12-21
---

# layering

## What it checks

No file of the domain names the application, the infrastructure, a path or any input and output of the standard library. No file of the application names the infrastructure or any input and output. In `soroe-cli`, only `main.rs` names the infrastructure. No file of `soroe-mcp` names the infrastructure, the file system, the network, the environment or processes, since it has no composition root: `soroe-cli` chooses the adapters and hands them to it. A grouped import such as `std::{fmt, fs}` or `soroe_core::{...}` is refused in those places, so that it cannot hide a forbidden name. `crates/soroe-core/Cargo.toml` declares no dependency table, so the core stays on the standard library.

## Proof

On 2026-12-20, `use std::fs;` was added to `crates/soroe-core/src/domain/day.rs`. The command exited with 101 and printed `crates/soroe-core/src/domain/day.rs, line 1: std::fs`. Then `use crate::infrastructure::KnowledgeFiles;` was added to `crates/soroe-core/src/application/check.rs`, and `use soroe_core::infrastructure::KnowledgeFiles;` to `crates/soroe-cli/src/presentation.rs`. The command exited with 101 each time and named the file and the line. Seen on a local run: the CI job has not been seen failing yet.

On 2026-12-21, `use soroe_core::infrastructure::KnowledgeFiles;` was added as the first line of `crates/soroe-mcp/src/tools/check.rs`. The command exited with 101 and printed `crates/soroe-mcp/src reaches outwards (D-0009, D-0027):`, then `crates/soroe-mcp/src/tools/check.rs, line 1: infrastructure::` and `crates/soroe-mcp/src/tools/check.rs, line 1: soroe_core::infrastructure`. Then a `[dependencies]` table naming `serde_json` was added to `crates/soroe-core/Cargo.toml`, and the command, run without `--locked` so that it could build, exited with 101 and printed `crates/soroe-core/Cargo.toml declares dependencies (D-0036): dependencies`. Seen on a local run. Before that check was widened, `[dependencies.serde_json]` appended to the manifest went unseen, and so did `[target.'cfg(unix)'.dependencies.foo]`. After it was widened, `[dependencies.serde_json]` with `version = "1"` was appended to `crates/soroe-core/Cargo.toml`, and the command, run without `--locked`, exited with 101 and printed `thread 'the_core_depends_on_the_standard_library_only' panicked at crates/soroe-core/tests/architecture.rs:215:5:`, then `crates/soroe-core/Cargo.toml declares dependencies (D-0036): dependencies.serde_json`. The manifest and `Cargo.lock` were restored with `git checkout`. Seen on a local run.
