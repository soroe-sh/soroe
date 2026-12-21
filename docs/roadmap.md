# Roadmap

This file explains. The decisions in [`decisions/`](decisions) rule. The order of the steps is itself a proposed decision: [D-0022](decisions/D-0022-entry-gestures-ship-before-the-core.md).

## The incident log

Every misalignment incident met while soroe is built in this repository is logged and classified, as it happens. There is no fixed duration and no outside project: the repository is its own first client.

| What happened | Class |
| --- | --- |
| The information did not exist | Capture |
| It existed and was not read | Distribution |
| It was read but was stale or ignored | Authority |
| A check existed but verified nothing | Proof |
| People really disagreed | Outside the scope of soroe |

The split confirms the order of the steps or changes it. It comes from one repository with one owner, so it says what goes wrong here, and not yet what goes wrong in a team.

[D-0034](decisions/D-0034-the-core-mcp-and-a-first-interface-are-built-now.md), proposed, departs from this: it lets the core, the MCP server and a first interface be built while the log is kept. Until an owner rules between it and D-0022, D-0034 is applied.

What this repository holds today is not product code yet. It is the skeleton that lets the project follow its own conventions from the first commit ([D-0016](decisions/D-0016-soroe-is-its-own-first-client.md)): the knowledge files, and the command that checks them.

## Two entry gestures

The first use must justify the install on its own, in the CLI, with no server and no interface.

| Gesture | What the user sees |
| --- | --- |
| Delivery canary | What each harness really loaded of its rules and skills, and what was lost silently |
| Gate proof | Which of their checks have never failed on a known violation |

Both reveal a problem the user did not know they had. Which one ships first is an [open question](open-questions.md).

The work in hand is in [`tickets/`](tickets), and `soroe board` lists it by status.

## Six steps

Each step is useful on its own, and each one ships before the next starts.

1. **Entry gestures.** Delivery canary and gate proof, in the CLI only, starting with one harness. No journal, no server, no interface.
2. **Core.** Journal on git refs, scopes, a SQLite projection, MCP, hooks, the adapter for the first harness. The first user works alone with agents. This step confirms or kills the thesis without a platform.
3. **Memory and decisions.** The promotion cycle, candidates shipped with their check, the decision graph and the integrity queries. Adapters for two more harnesses.
4. **Threads and tickets.** Native tracker, intent record per merge request, read-only desktop app.
5. **Server mode.** Shared projections, team conversation in real time, mirror to the tracker and the chat in place.
6. **Execution.** Agent runs in isolated pods, ephemeral environments per thread, browser tests, web access and artefacts.

The least differentiating bricks come late: the board is a read-only view in step 4, and execution is last.

### Where this repository stands

Before step 1. `soroe gates` already prints this repository's gate registry with the day each gate was last seen failing, which is the gate proof gesture applied to soroe itself. It does not yet look at anyone else's checks.

## Risks and guardrails

The main risk is scope: nine needs and six surfaces for a very small team.

| Risk | Guardrail |
| --- | --- |
| Scope too wide | A useful gesture from step 1, and each step shipped before the next |
| Drift into infrastructure | Never rewrite a harness, a versioned database or a capture tool. Storage stays plain |
| Slide into orchestration | A test for every feature: does it serve governing, or running agents? |
| Adoption cost | Tracker, wiki and chat are replaced only for those who can. The others get a one-way mirror |
| Authority in git | Whoever can push can write a ref. Events are signed, and the projection ignores authors with no authority over the scope |
| Privacy | Raw sessions are private and ephemeral. Only the distillate is shared |
| Erasure | Immutable git history conflicts with the right to erasure, so no personal data goes in the journal |
| Review saturation | One queue per scope, ordered by recurrence, with candidates shipped with their check |
| Time-consuming interface | A thin shop window on a solid core, read-only first |
| Contradictory target | A cluster aims at the enterprise, which has imposed tools. Local mode aims at the solo developer. The core serves both, and the server is optional |
| Platform competition | Stay on integrity and traceability, which nobody puts at the centre |
