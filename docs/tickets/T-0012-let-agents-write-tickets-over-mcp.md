---
id: T-0012
title: Let agents write tickets over MCP
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0009, D-0029, D-0034]
after: [T-0011]
---

# T-0012: Let agents write tickets over MCP

## Goal

An agent that works through MCP should open a ticket and change its status through the same core as the command line, with the same refusals.

## Done when

- The MCP server offers a tool to open a ticket and a tool to change a status.
- A refusal by a rule reaches the agent as a message that names the rule.
- What the tools write passes the check.
