---
id: D-0047
title: soroe is under the MIT licence
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-21
---

# D-0047: soroe is under the MIT licence

## Decision

soroe is published under the MIT licence. The text is in `LICENSE` at the root of the repository, and every crate declares the licence through the workspace.

## Why

soroe runs in the hooks of every developer and in CI, so a team must be able to adopt it without a legal review, and a permissive licence passes everywhere. Its dependencies are under `MIT OR Apache-2.0`, which MIT code may use.

The dual `MIT OR Apache-2.0` that most Rust projects use was proposed, for the explicit patent grant of Apache-2.0. The owner chose MIT alone. A copyleft licence such as the AGPL was ruled out because many companies forbid it, and a source-available licence because it is not open source.

## Check

The gate `licensed-crates`.
