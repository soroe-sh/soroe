# Gates

A gate is a deterministic check that enforces one or more decisions. This directory is the registry: one file per gate, named `<id>.md`.

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | The file name without `.md` |
| `title` | yes | What the gate guarantees, in a few words |
| `enforces` | yes | List of decision ids. At least one, and none of them replaced or rejected |
| `command` | yes | The command that runs the gate from the repository root |
| `proven` | yes | The date the gate was last seen failing on a known violation, as `YYYY-MM-DD`, or `never` |

The body has two sections: `## What it checks` and `## Proof`. The proof says which violation was injected and what the gate answered.

## Adding a gate

1. Write the check and add it as a step of `.github/workflows/gates.yml`. The step name is the gate id and its `run` line is the gate's `command`. A test refuses any difference.
2. Inject a violation and watch the gate fail. A gate that has only ever passed proves nothing: see [D-0005](../decisions/D-0005-a-gate-is-proven-by-a-failure.md).
3. Record the date in `proven` and describe the violation under `## Proof`.

`soroe gates` prints the registry and counts the gates never proven.
