---
id: D-0049
title: "An artefact is a text file made with an existing tool"
status: accepted
scope: cross-cutting
origin: stated
date: 2026-12-21
---

# D-0049: An artefact is a text file made with an existing tool

## Decision

A whiteboard, a mind map, a diagram, a presentation or a note is kept in the repository as text: Markdown, Mermaid, HTML, or the text format of an existing tool, such as the JSON of Excalidraw. soroe integrates existing tools to draw and to show them. It does not build an editor of its own.

The repository holds no binary file, and no text file that embeds one as base64 data.

## Why

Text is small, git shows what changed in it, and a check can read it: that it parses, that its links resolve, that the files and decisions it names exist. A binary file grows the repository for ever, since git does not forget, and nothing in it can be checked. An image embedded in an HTML page or in a drawing is a binary file under another name.

Good tools to draw and to present already exist and agents already write their formats. Writing another one would be soroe hosting instead of governing (D-0001), and writing again what exists (D-0020).

On 2026-12-21 an owner of the cross-cutting scope stated that most content should be Markdown, Mermaid, HTML or any text-based data, that existing tools such as Excalidraw are integrated, and that limits are needed. Raw session transcripts stay out of the repository for the reasons D-0012 gives.

## Check

The gate `text-only`. It finds a binary file as git does, by its content, and embedded data by the form of a `data:` address. No limit on the size of a text file is set yet: T-0026 chooses it, with the formats and the tools.
