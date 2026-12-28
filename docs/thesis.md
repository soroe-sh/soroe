# Thesis

This file explains. The decisions in [`decisions/`](decisions) rule.

soroe (揃え, "to bring into alignment", said so-ro-eh) is a control plane that makes sure a team's decisions really apply to the code, whatever agent harness is in use.

## Alignment, not centralisation

Every team has a wiki, and none is aligned because of it.

- **The test.** Centralisation is satisfied when whoever searches finds. Alignment is satisfied when whoever did not search still acts correctly.
- **What agents change.** An agent reads everything every time and takes dozens of small decisions per session. Divergence builds up at machine speed while the safeguards stay at human speed.
- **The unit.** The central object is the decision, not the document: a scope, an author, a status, a rationale, what it replaces, and a form that can be checked.

Said concretely: soroe scales the architect.

## What goes wrong today

The dominant problem is neither capture nor storage. The information exists, but it does not arrive, is not reliable, or was never validated.

### In a team

- **Sources never confronted.** Tickets, wiki, whiteboard, git, chat and knowledge base live apart. They are not maintained the same way, and each harness only knows some of them.
- **Skills ignored.** A skill is only used if the model decides to call it.
- **Uneven AI review.** It skips skills, ignores parts of the application, and its result depends on each person's harness.
- **Individual memory.** Each developer and their agents learn alone.
- **History that depends on each person.** Commit quality varies, and the intent is lost at the squash.

### In day-to-day work with agents

| Behaviour | Example |
| --- | --- |
| A green check that verified nothing | A linter called with a badly passed file list exits with 0 without analysing anything, and several agents report a clean lint |
| Context degrades silently | A stray `: ` in a YAML description unloads a set of skills, in a commit that only meant to fix style |
| AI review feeds itself | Each fix adds code that the next review flags, and part of the fixes ends up withdrawn |
| Rules drawn from code encode accidents | Practice notes reverse-engineered from the code describe what happened to be there, not what was chosen |
| Generic skills contradict local decisions | A catalogue skill prescribes the opposite of the repository's own rules |
| Knowledge stays stuck on one machine | Agent memories are never synchronised between machines or people |
| Human promotion saturates | The triage queue runs late and candidate lists stay untouched for months |

**Consequence.** Capture is abundant and nearly free. The bottleneck is the rate of human validation.

## Nine needs

All of them are served by the same core.

| # | Need | Answer |
| --- | --- | --- |
| 1 | Alignment | Explicit decisions, distributed, with drift detected |
| 2 | Deterministic checks first | Compilation, tests, lint and architecture tests as gates. AI review is the last net |
| 3 | Multiple sources | A map of authority (which source rules on what) and reconciliation of contradictions |
| 4 | Push rather than pull | Context is pushed to the point of decision, per harness, and its delivery is verified |
| 5 | Shared memory | Promotion from personal to team, by scope, with review |
| 6 | History and intent | An intent record distilled per merge request, attached to it, which survives the squash |
| 7 | Project in threads | A main thread, sub-threads, a board derived from events, everything traced |
| 8 | Endless team conversation | A project thread with several authors and an LLM, from which tickets and merge requests come |
| 9 | Visual restitution | Versioned artefacts that can be regenerated from the journal |

## Kinds of knowledge

| Kind | Shareable | Condition |
| --- | --- | --- |
| Preference | No | Stays personal |
| Fact | Yes | Carries its provenance and a date to revalidate it |
| Procedure | Yes | Backed by a check where possible |
| Decision | Yes | Validated by the authority of its scope |

## Design principles

Ten rules settle the choices to come. Each one is a decision of this repository.

| Principle | Decision |
| --- | --- |
| Govern, do not host | [D-0001](decisions/D-0001-govern-do-not-host.md) |
| Govern, do not execute | [D-0002](decisions/D-0002-govern-do-not-execute.md) |
| What must always happen is a check, not a skill | [D-0003](decisions/D-0003-what-must-always-happen-is-a-check.md) |
| AI writes checks, it does not judge | [D-0004](decisions/D-0004-ai-writes-checks-it-does-not-judge.md) |
| A gate is proven by a failure | [D-0005](decisions/D-0005-a-gate-is-proven-by-a-failure.md) |
| Deterministic for what applies, probabilistic for what helps | [D-0006](decisions/D-0006-deterministic-for-what-applies.md) |
| AI explores, deterministic checks lock | [D-0007](decisions/D-0007-ai-explores-deterministic-checks-lock.md) |
| Every piece of knowledge keeps its origin | [D-0008](decisions/D-0008-every-piece-of-knowledge-keeps-its-origin.md) |
| One write path | [D-0009](decisions/D-0009-one-write-path.md) |
| Without the database, everything rebuilds from git | [D-0010](decisions/D-0010-everything-rebuilds-from-git.md) |
