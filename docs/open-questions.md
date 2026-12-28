# Open questions

What is not decided. A question that gets an answer becomes a file in [`decisions/`](decisions) and leaves this list. Nothing here binds anyone.

## Product

- **Which entry gesture ships first**, the delivery canary or the gate proof? The incident log described in the [roadmap](roadmap.md) should settle it.
- **Do scopes already exist on a real project** (contexts, teams, code owners), or do they stay implicit and have to be drawn first?
- **Where does the incident log live**, and in what form, so that its classification can be counted?

## Storage

- **Custom git refs on forges.** How do GitHub and GitLab treat them on push, for visibility and for retention? A short test to run before step 2.
- **Event signing.** What identity does an agent have, and how is it tied to the authority of a scope?
- **Event format.** Schema, versioning, sortable identifiers.
- **Lessons from other git-backed trackers.** Some moved from files in git to a versioned database. Do their reasons apply to the journal?
- **SHA-256 repositories.** This repository uses git's SHA-256 object format, and its first CI run failed in a checkout action that expected 40-character ids. Which forges and tools does a team lose by choosing it, and does soroe accept both lengths wherever it stores a commit id?
- **Erasure.** What happens to a conversation message that must be deleted, when history is immutable?

## Knowledge format

- **Rules and skills.** Decisions, scopes and gates have a file format. Rules and skills do not have one here yet.
- **Scopes and code owners.** `docs/scopes` and `.github/CODEOWNERS` say the same thing twice. Should one be generated from the other, or should a gate compare them?
- **Decisions that no gate can enforce.** `soroe check` lists them. Is a decision allowed to state that it cannot be checked, so that the list only shows the ones that could be?

## Surfaces

- **Artefact rendering.** An embedded web view in the desktop app, and how to isolate HTML produced by an LLM.
- **Web access.** The desktop interface compiled for the browser, or a classic web interface?

## Hosted service

Raised by [D-0050](decisions/D-0050-the-hosted-service-is-the-paid-offer-and-keeps-no-knowledge-of-its-own.md), which is proposed.

- **Is the code of the service public**, and does it live in this repository or in another one?
- **What is paid.** A seat, a repository or a team, and what stays free in the service for a person who works alone.
- **Work that is not saved yet.** Two people who draw on one board at the same time need a state that git does not hold. Does it live in the browser until it is saved, or does the service keep it for a while, and for how long?
- **Who may commit from the browser.** Does a save go straight to a branch when the forge allows the person to push, or always through a pull request?
- **Forges after GitHub**, and a team that wants the service on its own machines.
- **The order.** Where the first slice goes among the steps of the [roadmap](roadmap.md), which puts the server mode fifth.

## Project

- **Tickets and threads.** A ticket is a file, a thread is a run of events in the journal. How does one point at the other once the journal exists?
