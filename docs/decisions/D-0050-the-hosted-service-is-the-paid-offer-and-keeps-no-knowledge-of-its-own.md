---
id: D-0050
title: The hosted service is the paid offer and keeps no knowledge of its own
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-28
---

# D-0050: The hosted service is the paid offer and keeps no knowledge of its own

## Decision

soroe has a hosted service, and it is what a team pays for. The command line, the MCP server, the hooks and the gates stay free under the MIT licence (D-0047) and work without the service.

A team starts by installing the application of soroe on a repository of its forge, GitHub first. Nothing is installed on a machine and nothing is configured: the service reads the repository and shows the knowledge it finds.

A person who does not use git reads and writes knowledge in the browser. What they save becomes a commit in their name or a pull request, written through `soroe-core` as on every surface (D-0009), and it passes the same gates as any other change.

Git stays the only durable storage of knowledge, and it is never optional. The service keeps an index that can be deleted and rebuilt from the repositories (D-0010). Of its own it keeps only what it needs to run: accounts, installations and billing.

The service draws and shows artefacts with existing tools, such as Excalidraw and JSON Canvas, and builds no editor of its own (D-0049). It runs no agent (D-0002).

## Why

On 2026-12-28 an owner of the cross-cutting scope gave three reasons for a hosted service: revenue, an easy start, and reaching the teammates who do not live in git.

- **Revenue.** A command line is hard to sell. A team pays for a place where all of its members work, and keeps the tools free.
- **An easy start.** Installing an application on a repository is one step. The local mode of D-0013 stays for whoever wants no service.
- **Teammates outside git.** A decision or a ticket is a file, so today only a person who commits can write one. In the browser, the person who knows the product writes it, and it still lands beside the code.

The idea first came as a workspace whose artefacts go to a git repository if needed. That would make the database of the service the truth. Knowledge would age there with no gate to catch it (D-0003, D-0048), and a team could not leave with what it wrote. So the service is a view of the repository and a way to write into it, and nothing more.

This holds with D-0001. The service hosts soroe, not the code: the repository stays on the forge, and the service plugs into it as the command line does. D-0013 names a server as a layer added later, and this decision says what that layer is and that it is the paid one.

Whiteboards, mind maps and trackers already exist, and soroe would not be different by drawing better. It is different when what a team writes lands as text beside the code, under the same gates.

## Check

None: nothing of the service is built. T-0028 holds its first slice. Two candidates once it exists: delete the index, rebuild it from the repository and fail if a page differs, which is the candidate of D-0010, and a test that the service writes knowledge through `soroe-core` only.

What this decision leaves open is listed in [open-questions.md](../open-questions.md) under "Hosted service".
