---
id: amended-decisions
title: An amended decision is dated and named
enforces: [D-0042]
command: printf '%s' "$PULL_REQUEST_DESCRIPTION" | cargo run --quiet --locked --package soroe-cli -- amendments --base "$BASE_REVISION" --main origin/main
proven: 2026-12-21
---

# amended-decisions

## What it checks

A decision is amended by a pull request when its id is in the decisions of the main branch and the words of its `## Decision` section differ between the base of the pull request and its head. The words are compared once runs of spaces and line breaks are read as one space, so a paragraph wrapped again is not an amendment. A decision is followed by its id, never by its file name, so a file renamed with its title is still the same decision. A decision that is not on the main branch is edited freely, also in a stacked pull request whose base is another branch.

For each amended decision, the gate refuses the pull request unless:

- the decision has an `amended` key at the head;
- that day is not the one the decision carries on the main branch, so that an earlier amendment is not taken for this one;
- that day is not earlier than the `amended` day the decision had at the base, or its `date` when it had none;
- the section `Decisions amended` of the description names the decision id, as a whole word such as `D-0042`.

The gate never compares a day with today, so it gives the same answer on any day. That a gate enforcing the decision is proven again is checked by `knowledge-check` on the same head.

The step runs on every pull request, also one opened by a dependency bot: a pull request that amends no decision passes whatever its description says. The CI checkout fetches the whole history with `fetch-depth: 0`, so that the base, `github.event.pull_request.base.sha`, and `origin/main` can be read. The head is the working tree, which is the merge commit that GitHub prepares for the pull request. The description reaches the command through the variable `PULL_REQUEST_DESCRIPTION` and the base through `BASE_REVISION`, never through the text of the script.

The command reads the decisions at each revision with `git rev-parse`, `git ls-tree` and `git cat-file`, each stopped after 5 seconds. It exits with 2 when git cannot run, when a revision names no commit, when the root is not the top of a git repository, or when a decision file at a revision cannot be read, and never takes that for an acceptance. When the knowledge of the working tree has problems, it prints them and exits with 1, as `soroe check` would.

Known limits. A decision deleted by the pull request is not an amendment here. A decision on the main branch can be amended only once a day, because a second amendment on the same day cannot carry a new day; a stack of pull requests that amends one decision twice on the same day passes, since the day differs from the one on the main branch. The gate checks that the amendment is dated and named, not that the day is the day of the merge.

## Proof

On 2026-12-21, the `## Decision` section of D-0024 was changed in the working tree, from "`AGENTS.md` stays short" to "`AGENTS.md` stays under one page", and the untouched `.github/pull_request_template.md` was given as the description, with `HEAD` as both base and main. The command exited with 1 and printed:

```text
docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:1: D-0024 is on the main branch and its `## Decision` section differs from the one at HEAD, so this change amends it: record the day of the amendment in an `amended` key (D-0042)
docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:1: D-0024 is on the main branch and its `## Decision` section differs from the one at HEAD, so this change amends it, but the pull request description does not name D-0024 under `## Decisions amended` (D-0042)

soroe: 2 problems in 1 file
```

Then `amended: 2026-12-21` was added to D-0024. The command exited with 1 and printed the problem that `knowledge-check` reports, ``docs/gates/agents-only.md:6: it enforces D-0024, amended on 2026-12-21, but it was last seen failing on 2026-12-20: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)``. Once `proven` of `agents-only` was set to 2026-12-21, it exited with 1 and printed ``docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:8: D-0024 is on the main branch and its `## Decision` section differs from the one at HEAD, so this change amends it, but the pull request description does not name D-0024 under `## Decisions amended` (D-0042)``. With `D-0024` written under `## Decisions amended`, it exited with 0 and printed `soroe amendments: D-0024 is amended, dated and named`. With `--base no-such-revision`, it exited with 2 and printed ``soroe: cannot read the decisions at `no-such-revision`: it names no commit that git can read here, so soroe cannot tell what changed (`git rev-parse --verify --end-of-options no-such-revision^{commit}` failed with exit status: 128: fatal: Needed a single revision)``. The files were restored with `git checkout` after the run. Seen on a local run: the CI job has not been seen failing yet.
