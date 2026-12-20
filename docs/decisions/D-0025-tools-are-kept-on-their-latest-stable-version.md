---
id: D-0025
title: Tools are kept on their latest stable version
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0025: Tools are kept on their latest stable version

## Decision

The toolchain, the CI actions and the dependencies are on their latest stable release. A version is still pinned, so that a gate gives the same answer on every machine, and the pin moves as soon as a release comes out. Whoever pins or adds a version looks up the latest release first, and does not rely on memory or on what a machine happens to have installed.

The Rust version is written in one place, `rust-toolchain.toml`.

## Why

An old version misses fixes and drifts further from the documentation and from what everyone else runs, and the upgrade gets harder the longer it waits. The first toolchain of this repository was pinned three releases behind because it was the one already installed.

## Check

The gate `latest-toolchain` fails when the pinned Rust is not the current stable release, so a new release turns the gates red until the pin moves. Dependabot proposes the bump for the toolchain, the CI actions and the crates (`.github/dependabot.yml`). Nothing checks that a CI action is on its latest release.
