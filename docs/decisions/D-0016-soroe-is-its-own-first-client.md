---
id: D-0016
title: soroe is its own first client
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0016: soroe is its own first client

## Decision

This repository follows soroe's conventions before the tool can enforce them all. Its knowledge lives in the files soroe reads, its gates are registered with their proof, and each new capability of soroe is applied here first.

## Why

Conventions written for others and never lived are guesses. Using them first shows what is missing.

## Check

The gate `knowledge-check` runs soroe on this repository. The gate `rust-tests` includes a test that this repository's knowledge is clean and that every registered gate is a CI step.
