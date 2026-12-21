---
id: D-0022
title: "The core, the MCP server and a first interface are built first"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-20
---

# D-0022: The core, the MCP server and a first interface are built first

## Decision

The work does not wait for the incident log. The order is: say which decisions apply to a file, serve that to agents over MCP, let agents write tickets over MCP, show the knowledge in a local page, then push the decisions into a first harness with a hook and link commits to sessions with a trailer. Each step is one ticket and one pull request, stacked on the one before.

The two entry gestures, the delivery canary and the gate proof, come after those steps. Misalignment incidents are logged in this repository as they happen (T-0003), and the choice between the two gestures (T-0005) is made on what the log holds. The journal on git refs waits for the test of custom refs (T-0004).

The six steps of `docs/roadmap.md` stay the longer view, and what the log shows may change their order.

## Why

This decision first put the entry gestures and two weeks of incident logging before any product code. On 2026-12-21 an owner of the cross-cutting scope asked for pull requests to be stacked until there is a proper core, CLI, MCP server and interface, and said in review that two weeks on an outside project are not available. The request is the owner's. The order of the steps and what each step holds are inferred by an agent.

The steps are ordered by what governs soonest. Knowing which decisions apply to a file is the centre of the thesis, and every surface needs it. MCP comes before the interface because agents are the first readers of decisions.

The entry gestures keep their reason: the first use must justify the install on its own, and they need no journal, no projection and no server. The risk of this order is real: it builds before the incident log has shown which problem is the most frequent. The steps chosen here are the ones every outcome of the log needs.

## Check

None. The order of work is a matter for review, not for a gate. The details are in `docs/roadmap.md`.
