---
id: knowledge-check
title: The knowledge files hold together
enforces: [D-0008, D-0011, D-0012, D-0016, D-0017, D-0035, D-0042]
command: cargo run --quiet --locked --package soroe-cli -- check
proven: 2026-12-21
---

# knowledge-check

## What it checks

Every decision, scope, gate and ticket of this repository is well formed, every path pattern of a scope can be read, and every link between them points at something that exists and is still in force.

Every day is a day of the calendar. No file holds the same level-2 heading twice, such as a second `## Decision` that would change the rule while soroe reads the first (D-0017, D-0042). A decision's `amended` day is not earlier than its `date`. A gate whose `proven` value is `never`, or a day earlier than the `amended` day of a decision it enforces, is refused: an amended rule needs its gates to be seen failing again (D-0042).

## Proof

On 2026-12-20, the scope of D-0001 was changed to `billing`, which does not exist. The command exited with 1 and printed ``docs/decisions/D-0001-govern-do-not-host.md:5: `billing` is not a scope``. On 2026-12-21, the ticket T-0005 was made to come after `T-0042`, which does not exist. The command exited with 1 and printed ``docs/tickets/T-0005-decide-which-entry-gesture-ships-first.md:8: it comes after `T-0042`, which does not exist``. On 2026-12-21, the pattern `crates/?/src` was added to the `paths` of the scope `cross-cutting` in a copy of `docs/`. The command, run with `--root` on that copy, exited with 1 and printed ``docs/scopes/cross-cutting.md:5: `crates/?/src` is not a path pattern: `?` is not allowed; a pattern is segments separated by `/`, where `*` stands for any characters inside one segment and a whole `**` segment for any number of segments``. Seen on a local run: the CI job has not been seen failing yet.

On 2026-12-21, `amended: 2026-12-19` was added to D-0024, whose `date` is 2026-12-20. The command exited with 1 and printed ``docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:8: it is amended on 2026-12-19, earlier than 2026-12-20, the `date` on which it was written``. Then `amended: 2026-12-21` was added to D-0024, which the gate `agents-only`, proven on 2026-12-20, enforces. The command exited with 1 and printed ``docs/gates/agents-only.md:6: it enforces D-0024, amended on 2026-12-21, but it was last seen failing on 2026-12-20: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)``. The file was restored with `git checkout` after each run. Seen on a local run.

On 2026-12-21, `\n## Decision\n\nAGENTS.md may be long.\n` was appended to D-0024. The command exited with 1 and printed ``docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:26: the heading `## Decision` is already on line 12: soroe reads one section of each title and a reader cannot tell which, so keep one and merge the other into it``. Then the `date` of D-0024 was set to `2026-02-30`. The command exited with 1 and printed ``docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:7: `2026-02-30` is not a date: write YYYY-MM-DD, a day that exists in the calendar``. The file was restored with `git checkout` after each run. Seen on a local run.
