---
id: layering
title: Dependencies point inward
enforces: [D-0009, D-0027, D-0036]
command: cargo test --locked --package soroe-core --test architecture
proven: 2026-12-21
---

# layering

## What it checks

No file of the domain names the application, the infrastructure, a path or any input and output of the standard library. No file of the application names the infrastructure or any input and output. In `soroe-cli`, only `main.rs` names the infrastructure. No file of `soroe-mcp` names the infrastructure, the file system, the network, the environment or processes, since it has no composition root: `soroe-cli` chooses the adapters and hands them to it. A grouped import such as `std::{fmt, fs}` or `soroe_core::{...}` is refused in those places, so that it cannot hide a forbidden name. The test `the_core_depends_on_the_standard_library_only` asks Cargo itself, with `cargo tree --package soroe-core --edges normal,build,dev --target all --prefix none --offline`, and refuses any package other than `soroe-core` in the answer, so that no way of writing a dependency in `crates/soroe-core/Cargo.toml` goes unseen.

## Proof

On 2026-12-20, `use std::fs;` was added to `crates/soroe-core/src/domain/day.rs`. The command exited with 101 and printed `crates/soroe-core/src/domain/day.rs, line 1: std::fs`. Then `use crate::infrastructure::KnowledgeFiles;` was added to `crates/soroe-core/src/application/check.rs`, and `use soroe_core::infrastructure::KnowledgeFiles;` to `crates/soroe-cli/src/presentation.rs`. The command exited with 101 each time and named the file and the line. Seen on a local run: the CI job has not been seen failing yet.

On 2026-12-21, `use soroe_core::infrastructure::KnowledgeFiles;` was added as the first line of `crates/soroe-mcp/src/tools/check.rs`. The command exited with 101 and printed `crates/soroe-mcp/src reaches outwards (D-0009, D-0027):`, then `crates/soroe-mcp/src/tools/check.rs, line 1: infrastructure::` and `crates/soroe-mcp/src/tools/check.rs, line 1: soroe_core::infrastructure`. Then a `[dependencies]` table naming `serde_json` was added to `crates/soroe-core/Cargo.toml`, and the command, run without `--locked` so that it could build, exited with 101 and printed `crates/soroe-core/Cargo.toml declares dependencies (D-0036): dependencies`. Seen on a local run. A hand-written reader of the manifest had been fooled by three forms that Cargo accepts: `[target]` with `'cfg(unix)' = { dependencies = { xdep = { path = "/tmp/fix-t0011/dep" } } }`, a table `[target.'cfg(target_os = "]")'.dependencies]`, and a table named `["depend\u0065ncies"]`. So the reader was removed and the check now asks Cargo. Each of the three forms was appended to `crates/soroe-core/Cargo.toml` with a local crate `xdep` as its target, and so was `[dependencies.serde_json]` with `version = "1"`; the command, run without `--locked`, exited with 101 each time. For the three forms it printed `soroe-core depends on more than the standard library (D-0036): xdep v0.1.0 (/tmp/fix-t0011/dep)`. For `serde_json` it printed `cargo could not resolve soroe-core, so it cannot be shown to depend on the standard library only (D-0036):` followed by Cargo's error that it could not download a crate offline, so that case fails closed without naming the dependency. A `[target.'cfg(windows)'.dependencies]` table was refused the same way on a Linux host. The manifest and `Cargo.lock` were restored with `git checkout` after each one. Seen on a local run.
