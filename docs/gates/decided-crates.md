---
id: decided-crates
title: Every third-party crate is named in a decision
enforces: [D-0020]
command: cargo test --locked --package soroe-core --test crates
proven: 2026-12-21
---

# decided-crates

## What it checks

`Cargo.lock` lists every package of the build. A package with a `source` comes from outside the workspace, and a package without one is a member. Every outside package that a member lists among its dependencies must be named, between backticks, in a decision whose status is `accepted` or `proposed`.

Known limits. A crate that comes only through another crate is not asked for a decision: the decision on the crate that brings it is where its tree is weighed. The gate checks that a decision names the crate, not that the decision compares alternatives. Normal, build and test dependencies are treated alike.

## Proof

On 2026-12-21, `itoa` was added to the dependencies of `soroe-cli` and `Cargo.lock` was updated. The command exited with 101 and printed ``no decision in force names the crate `itoa`, which soroe-cli depends on``. Seen on a local run: the CI job has not been seen failing yet.
