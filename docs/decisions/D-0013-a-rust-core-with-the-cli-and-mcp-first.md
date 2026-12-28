---
id: D-0013
title: "A Rust core, with the CLI and MCP first"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-20
---

# D-0013: A Rust core, with the CLI and MCP first

## Decision

soroe is one Rust library with several surfaces. The CLI comes first, then the MCP server and the hooks. It works locally and offline, with no server. A server and a cluster are optional layers added later for real time, web access and agent runs.

## Why

A single local binary is adopted by running it in an existing repository, with nothing to migrate. Requiring a server from day one would exclude solo developers and small teams.

## Check

None. The workspace layout reflects it: `soroe-core` holds the rules, `soroe-cli` is a thin surface.
