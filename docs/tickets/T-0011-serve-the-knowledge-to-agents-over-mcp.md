---
id: T-0011
title: Serve the knowledge to agents over MCP
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0009, D-0013, D-0020, D-0022]
after: [T-0010]
---

# T-0011: Serve the knowledge to agents over MCP

## Goal

Agents in every harness should read the decisions of the place where they work without shelling out. Serve the read side of the core over the Model Context Protocol on standard input and output.

## Done when

- A command starts an MCP server that a harness can register, with no server process to keep running.
- An agent can ask which decisions apply to given paths, read one decision, list the tickets and run the check.
- How JSON is read and written is settled by a decision.
- A test plays a session against the server and checks the answers.
