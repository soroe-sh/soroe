---
id: T-0026
title: "Choose the text formats, the tools and the size limit of artefacts"
status: todo
scope: cross-cutting
date: 2026-12-21
decisions: [D-0049, D-0020]
---

# T-0026: Choose the text formats, the tools and the size limit of artefacts

## Goal

D-0049 says an artefact is text made with an existing tool, and names no tool and no size. Compare the tools for whiteboards, mind maps, diagrams and presentations, choose their formats, and set the limit on the size of a text file.

The owner pointed at Obsidian and its plugins as a source of ideas, for the views as much as for the data they produce. What to look at there:

- A vault is a folder of Markdown files with front matter, and the application is an index over them that can be thrown away.
- JSON Canvas, the open format of its whiteboards, whose cards can name files of the repository.
- Bases and Dataview, where a table or a board is a query over front matter and not a document.
- Mermaid in Markdown, the graph of links, and the plugins that keep a drawing, a board or a slide deck as text.

Obsidian has no owner, no review and no check, so it is a model for the formats and the views, not for keeping knowledge true.

## Done when

- A decision names the formats and the tools, with the alternatives compared.
- The gate text-only refuses a text file over the limit the owner chose.
- soroe check reads the files and decisions an artefact names and refuses one that does not exist.
