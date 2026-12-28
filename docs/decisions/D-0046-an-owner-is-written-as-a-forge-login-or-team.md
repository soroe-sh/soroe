---
id: D-0046
title: "An owner is written as a forge login or team, one way, without regard to case"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0046: An owner is written as a forge login or team, one way, without regard to case

## Decision

An owner, in the `owners` key of a scope and in `soroe init --owner`, is a forge login, such as `ana`, or a team, written as names joined by `/`, such as `acme/core`. Each name is made of ASCII letters, digits, `-`, `_` and `.`, and starts with a letter, a digit or `_`.

Anything else is refused: a login written with `@`, such as `@ana` or `@acme/core`, for which the message gives the login without it, an email address, a name with a space, a comma or a letter outside ASCII, an empty name, and a name that starts with `-` or `.`.

Two owners that differ only by the case of their letters are the same owner. `soroe init --owner ana --owner Ana` writes `ana` once, as it was given first.

## Why

An owner is who validates the knowledge of a scope, and a later check will compare the owners with the forge: that a pull request that rules on a decision is approved by one of them, or that `.github/CODEOWNERS` agrees. That check needs one way to write an owner, the way the forge names a person or a team, so that `@ana`, `ana` and `Ana` do not read as three people.

The format covers the user names, organizations and teams of GitHub and GitLab, GitLab user names that start with `_` included. It is wider than either on some points, such as a name that ends with `.`, which GitHub refuses: soroe checks the form, not the rules of each forge. Neither forge lets two accounts differ only by the case of their letters, so soroe compares owners the same way. An email address names a person, not an account on the forge, so it is refused.

The format does not say that the login exists on the forge: nothing checks that yet.

## Check

The unit tests of `crates/soroe-core/src/domain/owner.rs` list what is taken and what is refused, and that owners compare without regard to case. `crates/soroe-core/tests/knowledge.rs` checks that `soroe check` reports an owner written with `@` in a scope file, and the tests of `crates/soroe-cli/src/arguments.rs` that `--owner` refuses one and writes `ana` once for `--owner ana --owner Ana`.
