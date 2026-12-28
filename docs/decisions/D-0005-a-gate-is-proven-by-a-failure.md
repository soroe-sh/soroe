---
id: D-0005
title: A gate is proven by a failure
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0005: A gate is proven by a failure

## Decision

A gate is trusted only after it has been seen failing on a known violation. The date of that failure is recorded in the gate's file, under `proven`. A gate that has only ever passed is marked `never`.

## Why

A check can be green because it checks nothing: a linter that receives an empty list of files exits with 0. Only a failure on a violation injected on purpose shows that the gate looks at what it claims to look at.

## Check

None that blocks. `soroe gates` lists every gate with the date it was last seen failing and counts the ones never proven. An unproven gate is visible, not forbidden.
