---
id: D-0020
title: "A library that does the job better is used, and each one is chosen by a decision"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0020: A library that does the job better is used, and each one is chosen by a decision

## Decision

soroe does not write again what a library already does better. When a well-kept library does a job better than code written here would, soroe uses the library.

A library is chosen with care. A third-party crate enters the workspace by a decision that names it, lists the alternatives that were compared, writing the code here being one of them, and says why this one was kept.

## Why

An owner of the cross-cutting scope stated it on 2026-12-21: do not reinvent the wheel, rely on libraries that do the job better and make the work simpler, choose them carefully and evaluate every alternative.

A parser, a protocol or a command line written here is a second product to maintain, and its gaps become defects of soroe. A dependency is also a choice about the stack and a door for someone else's code, so it is weighed and recorded, not taken by whoever needed one function.

This decision first started the workspace on the standard library alone, and parts were written by hand under it. They are to be compared with the libraries that exist.

## Check

The gate `decided-crates` refuses a crate that a member of the workspace depends on and that no decision in force names. Whether the alternatives were really compared is a matter for review.
