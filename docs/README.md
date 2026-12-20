# Documentation map

This directory holds two kinds of files, and they do not have the same weight.

| Kind | Where | Weight |
| --- | --- | --- |
| Knowledge | [`decisions/`](decisions), [`scopes/`](scopes), [`gates/`](gates) | It rules. soroe reads it and checks it |
| Explanation | The other `.md` files here | It explains. It restates decisions in prose and adds what is not decided yet |

## Which source rules

When two sources disagree, the first one in this list wins, and the other one is a bug to fix.

1. A gate. What CI refuses is refused, whatever a text says.
2. An `accepted` decision, then a `proposed` one. A `replaced` or `rejected` decision rules on nothing.
3. [`AGENTS.md`](../AGENTS.md), which is a summary of the decisions for harnesses.
4. The explanations in this directory.
5. Anything outside the repository: a conversation, a ticket, a document, an agent's memory. It does not exist for soroe until it is a file here.

## Where to find what

| File | Answers |
| --- | --- |
| [thesis.md](thesis.md) | What problem soroe solves, and for whom |
| [architecture.md](architecture.md) | How it is built: the core, the storage in git, the surfaces |
| [roadmap.md](roadmap.md) | In what order, and what has to be validated first |
| [positioning.md](positioning.md) | What exists already, and where soroe differs |
| [glossary.md](glossary.md) | What each term means |
| [open-questions.md](open-questions.md) | What is not decided |
| [decisions/](decisions) | What is decided, one file each |
| [scopes/](scopes) | Who has authority over what |
| [gates/](gates) | Which checks enforce the decisions, and the proof that each one can fail |

## How knowledge changes

1. Anyone, person or agent, proposes a decision as a new file with `status: proposed`. An agent that worked something out by itself sets `origin: inferred`.
2. An owner of the scope rules. Merging the pull request that sets `status: accepted` is the validation. So is merging one that sets `rejected`.
3. A decision is never edited to say something else. A new decision lists the old one under `replaces`, and the old one takes the status `replaced` in the same pull request.
4. An open question that gets an answer becomes a decision and leaves [open-questions.md](open-questions.md).
5. A decision that can be checked gets a gate. The gate is registered in [`gates/`](gates) once it has been seen failing on a known violation.

## Knowledge file format, version 0

A knowledge file is Markdown that opens with front matter. The format is deliberately narrow: a file that a lenient parser would half-read is refused here, because a rule that silently fails to load is the failure soroe exists to prevent. See [D-0017](decisions/D-0017-knowledge-files-are-markdown-with-strict-front-matter.md).

```markdown
---
id: D-0042
title: "Storage: one repository per level of confidentiality"
status: proposed
scope: cross-cutting
origin: stated
date: 2026-12-20
replaces: [D-0007]
---

# D-0042: Storage: one repository per level of confidentiality
```

- The file starts with a `---` line, and a second `---` line closes the front matter.
- Between them, every line is `key: value` with one space after the colon. No blank line, no indentation, no comment, no key twice.
- A key is made of lowercase letters, digits and hyphens, and starts with a letter.
- A value is plain text, text in double quotes, or a list on one line: `[a, b, "c, d"]`.
- Plain text must be quoted when it holds `: `, ` #` or a comma, when it ends with a colon, or when it starts with a character that YAML reserves.
- Quoted text cannot hold `"` or `\`.
- A key that the kind of file does not define is an error. So is a missing required key.

The keys of each kind are listed in [decisions/README.md](decisions/README.md), [scopes/README.md](scopes/README.md) and [gates/README.md](gates/README.md). A `README.md` in those directories is documentation and is not read as knowledge. Any other file there must be a knowledge file.

A link between two items is declared on one side only, so that it cannot contradict itself: a gate lists the decisions it `enforces`, a decision lists the ones it `replaces`, a scope names the one it `inherits` from.

## Checking

```sh
cargo run --package soroe-cli -- check   # every problem, as path:line: message
cargo run --package soroe-cli -- gates   # the gate registry and its proofs
```

`check` exits with 0 when the knowledge holds together, 1 when it found problems, and 2 when it could not run.

## What is not built yet

The journal, threads, candidates and their promotion queue, delivery to harnesses and the delivery canary are described in [architecture.md](architecture.md) and do not exist yet. Until they do, a pull request plays the part of the promotion queue and its description carries the intent record ([D-0021](decisions/D-0021-every-pull-request-carries-an-intent-record.md)).
