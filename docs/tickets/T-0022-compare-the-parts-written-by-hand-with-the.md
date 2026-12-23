---
id: T-0022
title: Compare the parts written by hand with the libraries that exist
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0020, D-0027, D-0036]
---

# T-0022: Compare the parts written by hand with the libraries that exist

## Goal

Several parts were written by hand while the workspace took no third-party crate: the front matter reader, the reader of Markdown headings, the HTTP server of the local page and the MCP loop. D-0020 now prefers a library that does the job better. The adapters live in `soroe-core`, which takes no crate, so the place of the infrastructure is part of the question.

## Done when

- For each part, a decision keeps the code written here or names the library that replaces it, with the alternatives compared.
- It is decided whether the infrastructure moves to a crate of its own so that an adapter can use a library while the domain and the use cases stay on the standard library.
- The heading forms that the second review of the amended-decisions gate found unread are read, by the library or by the code that stays.
