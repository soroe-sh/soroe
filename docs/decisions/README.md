# Decisions

A decision is a choice that binds the people and the agents working in its scope. One file per decision, named `D-0000-short-title.md`. The number is never reused.

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | `D-` and four digits, the same as in the file name |
| `title` | yes | The decision in a few words |
| `status` | yes | `proposed`, `accepted`, `replaced` or `rejected` |
| `scope` | yes | The id of a scope in [`../scopes`](../scopes) |
| `origin` | yes | `stated` by a person, `observed` in practice, or `inferred` by an agent |
| `date` | yes | The day it was written, as `YYYY-MM-DD` |
| `replaces` | no | List of the decision ids this one supersedes |

The body has three sections: `## Decision`, `## Why` and `## Check`. The last one names the gate that enforces the decision, or says plainly that nothing does yet.

## Life cycle

```
proposed ──▶ accepted ──▶ replaced
    └──────▶ rejected
```

- **proposed**: applied for now, waiting for an owner of the scope to rule. Anyone, person or agent, may propose.
- **accepted**: an owner of the scope validated it. Merging the pull request that sets this status is that validation.
- **replaced**: a later accepted decision lists it under `replaces`. The file stays, so the history reads without the tool.
- **rejected**: ruled out. The file stays, so that nobody proposes it again without new facts.

A decision is not edited to say something else. To change course, write a new decision that replaces it.

## Which gate enforces a decision

The link is declared once, on the gate: see `enforces` in [`../gates`](../gates). `soroe check` lists the decisions in force that no gate enforces.
