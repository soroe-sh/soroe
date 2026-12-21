---
id: T-0020
title: Choose a library for the command line and move the commands to it
status: done
scope: cross-cutting
date: 2026-12-21
decisions: [D-0020, D-0013]
after: [T-0019]
---

# T-0020: Choose a library for the command line and move the commands to it

## Goal

The owner asked for a command line inspired by git, powerful and pleasant to use. The parser was written by hand: no help on a subcommand, no suggestion on a mistyped command, no completion. D-0020 asks to compare the libraries that exist before choosing one.

## Done when

- A decision names the library, lists the alternatives that were compared, keeping the hand-written parser being one of them, and says why this one was kept.
- Every command and subcommand answers `--help`, and `soroe help <command>` works.
- A mistyped command gets a suggestion.
- Every command, option, output and exit code that exists today behaves as before, or the difference is listed in the pull request.
