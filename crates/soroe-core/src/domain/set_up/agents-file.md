# Agents

This repository uses soroe. The team's decisions live as Markdown files under `docs/`, and soroe brings them to every agent. This file is the only instruction file for every harness: do not write a `CLAUDE.md`.

## Before you edit a file

Run `soroe context <path>` for each file you will change. It lists the scopes the file belongs to and the decisions in force there. An `accepted` decision binds you. A `proposed` one applies until an owner of its scope rules on it.

## Work from a ticket

- `soroe board` lists the tickets of `docs/tickets` by status.
- `soroe ticket new --title <text> --scope <scope> --goal <text> --done-when <text>` opens one. Repeat `--done-when` for each condition.
- `soroe ticket status <ticket id> in-progress` when you start, `done` when the work is done, and `needs-human` when you cannot go further without a person's ruling.

Do not edit the front matter of a ticket yourself.

## Before you say the work is done

Run `soroe check`. It exits with 0 when the decisions, scopes, gates and tickets hold together, and prints each problem otherwise.

## Choices you make alone

List a choice that no decision covers in the pull request description, under "Choices made alone". It becomes a file in `docs/decisions` only with an owner of its scope. Never write as `accepted` a decision that you inferred.

`soroe --help` lists every command.
