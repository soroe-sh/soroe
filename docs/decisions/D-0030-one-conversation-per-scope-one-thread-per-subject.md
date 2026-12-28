---
id: D-0030
title: "One conversation per scope, one thread per subject"
status: accepted
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0030: One conversation per scope, one thread per subject

## Decision

A project has one conversation, and it is the front door: people say what they want there and soroe routes it. Nobody creates a conversation. If one becomes too crowded, it splits along scopes and nowhere else, so a conversation exists because a scope exists.

A subject is a thread, not a conversation.

- Before a thread opens, soroe looks for one that already covers it: same scope, same files, same decisions first, then semantic search as a helper. It proposes to join the existing thread, and a person confirms.
- Two threads in progress that touch the same files are shown as overlapping.
- Several threads may explore the same question on purpose. They are declared as alternatives of that question. The exploration has one ending: one alternative is kept, and the others are abandoned with their reason.

A conversation becomes a thread in this order.

1. A person asks for something, or mentions the agent.
2. soroe proposes the thread in the conversation: title, scope, goal, what done means, and the decisions it relies on.
3. A person with authority in that scope confirms.
4. The thread then exists as a ticket, as an event in the journal that points back to the messages it came from, and as a card in the conversation that shows its state.
5. The subject is discussed in the thread from then on. When the thread ends, one line returns to the conversation with the result and its merge request.

## Why

Several open conversations are several sources that nobody confronts, which is the first problem soroe sets out to solve. With one front door, nobody has to choose where to speak.

Talk can be untidy. What must not diverge is what binds, and only a decision binds. Two threads that pull apart meet when an owner of the scope has to rule, so the control point is the decision and not the conversation.

Parallel attempts are useful when they are declared. Left undeclared they are duplicates. Declared, they end with a choice and a written reason for each discarded option, which is what the intent record asks for.

## Check

None yet: neither the conversation nor the journal is built. Once they are, two things can be checked: every thread points back to the messages it came from, and no exploration is closed with more than one alternative kept.
