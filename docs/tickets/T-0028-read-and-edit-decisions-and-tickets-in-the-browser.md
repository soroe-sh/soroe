---
id: T-0028
title: Read and edit decisions and tickets in the browser
status: todo
scope: cross-cutting
date: 2026-12-28
decisions: [D-0050, D-0009, D-0010, D-0020]
---

# T-0028: Read and edit decisions and tickets in the browser

## Goal

A teammate who does not use git signs in with GitHub, picks a repository where the application of soroe is installed, and reads and edits its decisions and tickets in the browser, each save becoming a commit or a pull request. This is the first slice of the hosted service of D-0050, and it tests its three reasons at once: revenue, an easy start, and reaching the people who do not live in git.

## Done when

- An owner of the cross-cutting scope has ruled on D-0050, and has said where the code of the service lives and whether it is public.
- A person signs in with GitHub and sees the repositories where the application is installed, with nothing installed on their machine.
- For the repository picked, the decisions and the tickets are shown as `soroe-core` reads them, with the problems that `soroe check` finds. A repository that is not set up for soroe is shown as such.
- A decision or a ticket edited in the browser is saved as a commit in the name of the person or as a pull request, through the use cases of `soroe-core`, and what the core refuses is refused in the browser in the same words.
- Deleting the data of the service loses no knowledge: once the index is rebuilt from the repository, every page shows what it showed before.
- Each library and each outside service it relies on is chosen as D-0020 asks, at its latest stable version (D-0025).
