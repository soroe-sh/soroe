---
id: D-0028
title: "Agents keep using git: soroe captures with hooks and enforces at the merge"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0028: Agents keep using git: soroe captures with hooks and enforces at the merge

## Decision

soroe does not replace git commands and does not try to forbid them. People and agents commit, branch and push as usual. The work is split in three.

1. Capture is local. `soroe init` installs git hooks and harness hooks. At commit time they add a `Soroe-Session` trailer to the message and write the intent record to the journal. A capture that did not happen never blocks a commit.
2. Evidence lives in git: the trailer on the commit, and the record on the journal ref.
3. Enforcement is on the server. A required gate on the merge request refuses a change that has no intent record. Work that soroe did not see can exist on a branch, and cannot reach the main branch.

The gate asks for one record per merge request, not per commit, so it survives a squash. A change made by a person with no agent session passes with a record that says so.

A commit signature is not used as proof that soroe ran.

## Why

A git repository cannot refuse git. A wrapper is client-side: an agent can call the git binary, and people use editors, graphical clients and bots. Forbidding git in each harness is uneven, and it would turn soroe into the thing agents run through, against D-0001 and D-0002.

Hooks alone are not enough either. They are skipped with `--no-verify` and are absent from a fresh clone. They are fast feedback, not a guarantee.

A signature proves who holds a key, not which tool made the commit. An agent that calls git directly signs with the same key.

Refusing at push time needs a pre-receive hook, which only self-hosted forges offer. A required check on the merge request works on every forge.

Tools that capture agent sessions already work this way: they install hooks, link each commit with a trailer, store their data on dedicated refs, and leave git commands alone.

## Check

The gate `intent-record` covers the enforcement on the pull request: it refuses a description that has no intent record. Neither the capture nor the journal is built yet, so the check looks at the description of the pull request only, not at a record on the journal ref or a `Soroe-Session` trailer. The gate runs in CI, and it is a required check on the merge only once a person sets it so in the forge.
