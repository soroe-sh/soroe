# Positioning

This file explains, and it ages fast. It was gathered on 19 and 20 December 2026 from the public pages linked below. Check a line again before relying on it.

Competition is strong on running agents and weak on integrity between decisions and code.

| Existing | What it does | What soroe adds |
| --- | --- | --- |
| [Factory](https://factory.ai/news/software-factory), [Warp](https://www.warp.dev/articles/what-is-a-software-factory) | Platforms that run and orchestrate agents | Governance that does not depend on one runtime |
| [dotcontext](https://github.com/vinilana/dotcontext) and other shared context folders | Keep shared context in the repository | Verified delivery and drift detection, not only storage |
| [Entire](https://github.com/entireio/cli) | Captures agent sessions in a git branch | A distilled intent, not the raw transcript |
| [Zed DeltaDB](https://zed.dev/blog/introducing-deltadb) | Versions every operation, linked to the conversation | The same idea across editors and harnesses |
| [Plannotator](https://github.com/backnotprop/plannotator) | Review and annotation of agent plans, across harnesses | Team memory, decisions and tickets around the plan |
| [git-bug](https://github.com/git-bug/git-bug), [Beads](https://github.com/steveyegge/beads) | Tickets stored in git | Decisions, scopes and gates beside the tickets |

## Where soroe differs

- **Gate proof.** A registry of checks, each with the failure it was observed on.
- **Verified delivery.** A canary per harness that shows what each agent really loaded.
- **Promotion by scope.** Candidates shipped with their check, in a queue split by owner.
- **Traceability from decision to code.** A typed graph, with time travel.
- **Neutral and self-hosted.** Every harness, with the knowledge in your own repositories, readable without the tool.

## Plug in rather than rebuild

soroe does not rewrite what exists ([D-0001](decisions/D-0001-govern-do-not-host.md), [D-0002](decisions/D-0002-govern-do-not-execute.md)). Session capture tools are sources of candidates, plan annotation tools are sources of annotated plans, and the existing harnesses run the agents.
