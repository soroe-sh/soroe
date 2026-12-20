---
id: latest-toolchain
title: The pinned Rust is the latest stable release
enforces: [D-0025]
command: rustup toolchain install stable --profile minimal --no-self-update && test "$(rustc +stable --version)" = "$(rustc --version)"
proven: 2026-12-20
---

# latest-toolchain

## What it checks

The toolchain pinned in `rust-toolchain.toml` is the release that the `stable` channel gives today. The answer depends on the day: a new Rust release makes this gate fail until the pin moves.

## Proof

On 2026-12-20, the pin was `1.97.0` while stable was `1.100.1`. The command exited with 1. No violation had to be injected. Seen on a local run: the CI job has not been seen failing yet.
