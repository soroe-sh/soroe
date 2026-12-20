---
id: D-0019
title: "Rust code is formatted, lint-clean and does not panic"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0019: Rust code is formatted, lint-clean and does not panic

## Decision

Rust code is formatted by rustfmt with its defaults and passes clippy with warnings denied. `unsafe` is forbidden. `unwrap`, `expect` and `panic!` are denied outside tests: an error is a value that the caller handles. The toolchain is pinned in `rust-toolchain.toml`, so a gate gives the same answer on every machine.

## Why

Formatting and lint debates are settled once by a tool. A library that panics takes the decision away from its caller. An unpinned toolchain makes a gate pass on one machine and fail on another.

## Check

The gates `rust-fmt` and `rust-clippy`.
