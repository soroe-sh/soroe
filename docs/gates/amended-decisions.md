---
id: amended-decisions
title: An amended decision is dated and named
enforces: [D-0042]
command: printf '%s' "$PULL_REQUEST_DESCRIPTION" | cargo run --quiet --locked --package soroe-cli -- amendments --base "$BASE_REVISION" --main origin/main
proven: 2026-12-21
---

# amended-decisions

## What it checks

A decision is amended by a pull request when its id is in the decisions of the main branch and the words of its `## Decision` section at the head differ both from those at the base of the pull request and from those on the main branch. A rule that is at the head as it is on the main branch is not amended by the change, whatever an older base says, so a branch that merged main is not charged with what main amended since. The words are compared once runs of spaces and line breaks are read as one space, so a paragraph wrapped again is not an amendment. A decision is followed by its id, never by its file name, so a file renamed with its title is still the same decision. A decision that is not on the main branch is edited freely, also in a stacked pull request whose base is another branch.

For each amended decision, the gate refuses the pull request unless:

- the decision has an `amended` key at the head;
- that day is not the one the decision carries on the main branch, so that an earlier amendment is not taken for this one;
- that day is not earlier than the `amended` day the decision had at the base, or its `date` when it had none;
- the section `Decisions amended` of the description names the decision id, as a whole word such as `D-0042`;
- every gate that enforces the decision at the head is proven again by this pull request: the gate does not exist on the main branch, or its `proven` value or the words of its `## Proof` section differ from those on the main branch and, when it exists at the base, from those at the base. A gate whose proof is word for word the one it had before is refused on its `proven` line.

The gate also refuses a pull request in which a decision id of the main branch, present at the base, is no longer held by any decision file at the head, whether the file was deleted or renumbered. A decision that reached the main branch is amended in place, or keeps its file with `status: replaced` when another decision lists it under `replaces`. The refusal points at the file as it is on the main branch.

At a revision, every `## Decision` section of a decision file is part of its rule, and every `## Proof` section of a gate file is part of its proof, so a heading written twice on the main branch or at the base cannot hide a change. At the head, `soroe check` refuses a heading written twice.

The gate never compares a day with today, so it gives the same answer on any day. That a gate's `proven` day is not earlier than the `amended` day is checked by `knowledge-check` on the same head.

The step runs on every pull request, also one opened by a dependency bot: a pull request that amends no decision passes whatever its description says. The CI checkout fetches the whole history with `fetch-depth: 0`, so that the base, `github.event.pull_request.base.sha`, and `origin/main` can be read. The head is the working tree, which is the merge commit that GitHub prepares for the pull request. The description reaches the command through the variable `PULL_REQUEST_DESCRIPTION` and the base through `BASE_REVISION`, never through the text of the script.

The command reads the decisions and the gates at each revision with `git rev-parse`, `git ls-tree` and `git cat-file`, each stopped after 5 seconds. It exits with 2 when git cannot run, when a revision names no commit, when the root is not the top of a git repository, when a revision starts with `-` or holds `:`, which git could read as an option or as a path inside a revision, and never takes that for an acceptance. A decision or gate file at a revision that soroe cannot read there, or whose id another file there holds too, is not compared, and the command names it on a line `not compared:`. The knowledge of the working tree has no problem when the revisions are compared, so only a change that repairs such a file gets that far: read by hand what it does to the rule. When the knowledge of the working tree has problems, it prints them and exits with 1, as `soroe check` would.

Known limits. A decision on the main branch can be amended only once a day, because a second amendment on the same day cannot carry a new day; a stack of pull requests that amends one decision twice on the same day passes, since the day differs from the one on the main branch. The gate checks that the amendment is dated and named, not that the day is the day of the merge, and it never compares the day with the day of the merge. A decision id written inside a fenced block, or after a word such as "Not", under `Decisions amended` counts as naming it. An HTML comment that does not start its line and runs over several lines is not removed, so it can hide an id from a reader of the rendered description while the id still counts. A main revision with no `docs/decisions` directory passes every change with "amends no decision". With an old base, a change that puts back the wording a decision had at the base, after the main branch amended it, is not seen as an amendment: CI gives the base GitHub records, which is the tip of the main branch. Whether a proof is new is read from its `proven` value and its text, not from whether the gate was really seen failing, so one changed character in `## Proof` is enough. Four ways around the gate were found in review and are not closed yet (T-0018). A gate that enforced the amended decision and is deleted, or no longer lists it, is not looked at, and the command still says that the gates are proven again. A gate given another id counts as new and keeps its old proof. With a base older than the main branch, a decision that the main branch added since and that the change deletes is not seen as removed. A second heading written ` ## Decision` with a leading space, `## Decision ##`, with a tab after the hashes, or as a line underlined with dashes is read as text of the section above, while a forge renders it as a heading.

## Proof

On 2026-12-21, the `## Decision` section of D-0024 was changed in the working tree, from "`AGENTS.md` stays short" to "`AGENTS.md` stays under one page", and the untouched `.github/pull_request_template.md` was given as the description, with `HEAD` as both base and main. The command exited with 1 and printed:

```text
docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:1: D-0024 is on the main branch and its `## Decision` section differs from the one at HEAD, so this change amends it: record the day of the amendment in an `amended` key (D-0042)
docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:1: D-0024 is on the main branch and its `## Decision` section differs from the one at HEAD, so this change amends it, but the pull request description does not name D-0024 under `## Decisions amended` (D-0042)

soroe: 2 problems in 1 file
```

Then `amended: 2026-12-21` was added to D-0024. The command exited with 1 and printed the problem that `knowledge-check` reports, ``docs/gates/agents-only.md:6: it enforces D-0024, amended on 2026-12-21, but it was last seen failing on 2026-12-20: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)``. Once `proven` of `agents-only` was set to 2026-12-21, it exited with 1 and printed ``docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:8: D-0024 is on the main branch and its `## Decision` section differs from the one at HEAD, so this change amends it, but the pull request description does not name D-0024 under `## Decisions amended` (D-0042)``. With `D-0024` written under `## Decisions amended`, it exited with 0 and printed `soroe amendments: D-0024 is amended, dated and named`. With `--base no-such-revision`, it exited with 2 and printed ``soroe: cannot read the decisions at `no-such-revision`: it names no commit that git can read here, so soroe cannot tell what changed (`git rev-parse --verify --end-of-options no-such-revision^{commit}` failed with exit status: 128: fatal: Needed a single revision)``. The files were restored with `git checkout` after the run. Seen on a local run: the CI job has not been seen failing yet.

On 2026-12-21, D-0024, whose `date` is 2026-12-20 and whose gate `agents-only` was proven on 2026-12-20, had its `## Decision` changed from "`AGENTS.md` stays short" to "`AGENTS.md` stays under one page" and was given `amended: 2026-12-20`, with `agents-only` left as it was. A description holding only `## Decisions amended` and `D-0024` was given, with `HEAD` as both base and main. The command exited with 1 and printed:

```text
docs/gates/agents-only.md:6: it enforces D-0024, which this change amends, but its `proven` day and its `## Proof` section are those it had before, so its proof is the one of the main branch: inject a violation of the amended rule, watch the gate fail, and record that day in `proven` and the violation under `## Proof` (D-0005, D-0042)

soroe: 1 problem in 1 file
```

Then D-0024 was restored and renumbered instead: its file was moved to `D-0099-agents-md-is-the-only-instruction-file.md` with `id: D-0099` and the same changed rule, and `agents-only` was made to enforce D-0099. With the same description and revisions, the command exited with 1 and printed:

```text
docs/decisions/D-0024-agents-md-is-the-only-instruction-file.md:2: D-0024 is on the main branch, but no decision file at the head has this id: a decision that reached the main branch is never deleted or given another id; amend it in place and keep its id, or keep its file with `status: replaced` and list D-0024 under `replaces` in the decision that takes over its subject (D-0042)

soroe: 1 problem in 1 file
```

With `--base -n`, it exited with 2 and printed ``soroe: cannot read the decisions at `-n`: it starts with `-`, which git could read as an option: name the revision by a branch or a commit id``. The files were restored with `git mv` and `git checkout` after the runs. Seen on a local run.
