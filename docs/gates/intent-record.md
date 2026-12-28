---
id: intent-record
title: A pull request carries its intent record
enforces: [D-0021, D-0028, D-0031, D-0042]
command: printf '%s' "$PULL_REQUEST_DESCRIPTION" | cargo run --quiet --locked --package soroe-cli -- intent
proven: 2026-12-21
---

# intent-record

## What it checks

The description of the pull request has the six sections of the intent record, as level-2 Markdown headings with these exact titles: `Intent`, `Decisions applied`, `Decisions amended`, `Options discarded`, `Choices made alone` and `Gates`. `Decisions amended` lists the decisions of the main branch that the pull request amends, and says so when there are none (D-0042): a word such as `None` is content. Whether the decisions amended are named there is checked by the gate `amended-decisions`. Each section must have content. The content of a section is what lies between its heading and the next level-2 heading, once the HTML comments of the template are removed. A section that is absent and a section that is empty are reported as two different problems. A line inside a fenced code block is never taken for a heading.

A section heading is `## ` followed by the title, at the start of a line. Spaces around the title are ignored. A closing `##`, an indentation, or a tab after the hashes is not recognised, and the section is reported as missing. An HTML comment that starts a line, after at most three spaces, runs until the next `-->`, over as many lines as needed. A `<!--` in the middle of a line is removed only together with a `-->` on the same line, and is plain text otherwise. A fence that is never closed, or a comment that starts a line and is never closed, hides every section after it, and they are reported as missing.

The step runs on pull requests only, and it runs again when the description is edited. The description reaches the command through the environment variable `PULL_REQUEST_DESCRIPTION`, never through the text of the script, so that a description cannot inject a command.

A pull request opened by `dependabot[bot]` passes without a record, because the step does not run for it (D-0031). Every other gate still runs on it.

Known limit: it checks that the record is present, not that it is good. A line of text is enough to fill a section. Text after the last heading counts as content of the last section. A line that holds only `<!-->` is read as a comment that never closes, where GitHub closes it on the same line.

## Proof

On 2026-12-21, a description was piped to the command with the section `Decisions applied` holding only an HTML comment and the section `Choices made alone` removed. The command exited with 1 and printed ``soroe intent: section `Decisions applied` is empty`` and ``soroe intent: section `Choices made alone` is missing``. Then the untouched file `.github/pull_request_template.md` was piped to it. The command exited with 1 and printed one line for each of the five sections it had then, each saying it is empty. A complete description exits with 0 and prints `soroe intent: the intent record is complete`. Those were local runs. The CI job was seen failing too: on 2026-12-21, the pull request that adds this gate was opened without its `Options discarded` section. The step `intent-record` printed ``soroe intent: section `Options discarded` is missing``, exited with 1, and the job failed. The section was then added to the description.

On 2026-12-21, once the section `Decisions amended` was added, the untouched file `.github/pull_request_template.md` was piped to the command. It exited with 1 and printed one line for each of the six sections, each saying it is empty, among them ``soroe intent: section `Decisions amended` is empty``. Then a description with the five other sections filled and no `Decisions amended` section was piped to it. It exited with 1 and printed ``soroe intent: section `Decisions amended` is missing``. Seen on a local run.
