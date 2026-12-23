---
id: D-0042
title: A decision is amended in place
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0042: A decision is amended in place

## Decision

An id names a subject, not a wording. When the rule on a subject changes, the decision that holds it is edited and keeps its id. There is one decision per subject, and a pull request never holds two decisions on the same subject.

An amendment is validated like a new decision: an owner of the scope merges the pull request that carries it.

Until a decision has reached the main branch, it is edited freely. Once it has, an amendment that changes its `## Decision` section does three things.

1. The decision records the day in an `amended` key.
2. The pull request names the decision under a "Decisions amended" heading.
3. Every gate that enforces the decision is proven again in the same pull request.

A decision that has reached the main branch is never deleted. `replaces` remains for a subject that splits or merges. `rejected` remains for a proposal that was ruled out when no other decision covers its subject.

## Why

On 2026-12-21 an owner of the cross-cutting scope said in review that a pull request should not hold redundant decisions, and that a reader risks following an old decision without seeing the new one. An agent proposed this form and the owner agreed.

Three pairs of decisions on one subject had appeared within a day in this repository, and each was read as a contradiction. Replacing instead of editing comes from places that keep no reliable history. Here git keeps every earlier wording, and the merged pull request is the record of the amendment.

Editing in place has three costs, and each has its guard above. A rule could change quietly, so the change is dated and named. A gate could go on enforcing what the decision no longer says, so it is proven again. A past change cites the decision as it read then, and git answers that by date.

## Check

The gate `amended-decisions` refuses an amendment of a decision on the main branch that is not dated in its `amended` key, not named under "Decisions amended", or whose gates keep the proof they had before, and a pull request that takes away a decision of the main branch. The gate `knowledge-check` refuses an `amended` day earlier than `date`, a gate not proven again since the amendment of a decision it enforces, and a second `## Decision` heading. The gate `intent-record` requires the section "Decisions amended". Whether two decisions cover the same subject is a matter for review.
