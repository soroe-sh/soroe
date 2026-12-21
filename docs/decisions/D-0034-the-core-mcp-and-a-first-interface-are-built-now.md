---
id: D-0034
title: "The core, the MCP server and a first interface are built now"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
replaces: [D-0022]
---

# D-0034: The core, the MCP server and a first interface are built now

## Decision

Work goes on without waiting for the two weeks of incident logging. The order is: say which decisions apply to a file, serve that to agents over MCP, let agents write tickets over MCP, show the knowledge in a local page, then push the decisions into a first harness with a hook and link commits to sessions with a trailer. Each step is one ticket and one pull request, stacked on the one before.

The incident log (T-0003) is still worth keeping, and the choice between the two entry gestures (T-0005) still waits for it. The journal on git refs waits for the test of custom refs (T-0004).

Once accepted, this replaces D-0022, which put the entry gestures and the incident log before any product code. Until an owner rules, the two disagree on the order and this one is applied.

## Why

On 2026-12-21 the owner of the cross-cutting scope asked for pull requests to be stacked until there is a proper core, CLI, MCP server and interface. This decision is the reading of that request, written by an agent: the request is the owner's, the order of the steps and the choice of what each step holds are inferred.

The steps are ordered by what governs soonest. Knowing which decisions apply to a file is the centre of the thesis, and every surface needs it. MCP comes before the interface because agents are the first readers of decisions.

The risk that D-0022 named is real: this builds before the incident log has shown which problem is most frequent. The steps chosen here are the ones every outcome of the log needs.

## Check

None. The order of work is a matter for review, not for a gate.
