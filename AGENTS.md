# soroe

soroe is a control plane for software development with AI agents. It makes a team's decisions reach every agent harness and checks that they are followed. It governs: it does not host code and it does not run agents.

This file is the entry point for every harness, and the only one: there is no `CLAUDE.md` (D-0024). It stays short on purpose and points to the files that rule.

## Before you change anything

1. Read the decisions in `docs/decisions/`. An `accepted` decision binds you. A `proposed` one applies until an owner of its scope rules on it.
2. Find who has authority over the files you touch in `docs/scopes/`. `cargo run --package soroe-cli -- context <path>` lists the decisions in force for a file and the scopes it belongs to. Like every command of soroe, it finds the repository from any directory inside it, and reads a path from the directory it runs in.
3. When two sources disagree, `docs/README.md` says which one rules.

## Gates

Run every gate before you say the work is done. They are what CI runs.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --quiet --locked --package soroe-cli -- check
cargo test --locked --package soroe-core --test architecture
cargo test --locked --package soroe-core --test comments
cargo test --locked --package soroe-core --test crates
printf '%s' "$PULL_REQUEST_DESCRIPTION" | cargo run --quiet --locked --package soroe-cli -- intent
printf '%s' "$PULL_REQUEST_DESCRIPTION" | cargo run --quiet --locked --package soroe-cli -- amendments --base "$BASE_REVISION" --main origin/main
test -z "$(git ls-files '*CLAUDE.md')"
rustup toolchain install stable --profile minimal --no-self-update && test "$(rustc +stable --version)" = "$(rustc --version)"
grep -qx 'license = "MIT"' Cargo.toml && test -s LICENSE && test -z "$(grep -L -x 'license.workspace = true' crates/*/Cargo.toml)"
test -z "$(git diff --cached --numstat "$(git hash-object -t tree /dev/null)" | grep '^-')$(git grep -I -l -E 'data:[a-z]+/[a-z0-9.+-]+;base64')"
```

`docs/gates/` registers each gate with the decisions it enforces and the day it was last seen failing. A new gate is not trusted until you have injected a violation and watched it fail (D-0005).

Every pull request description carries the six sections of the template, and the gate `intent-record` refuses one that lacks a section or leaves it empty (D-0021). Its "Choices made alone" section is where you list what you decided without an owner's word. The gate checks that the sections are there, not that they are true: write them honestly. A pull request opened by a dependency bot is exempt (D-0031, proposed). To run the gate locally, put the description in `PULL_REQUEST_DESCRIPTION`.

When the rule on a subject changes, amend the decision that holds it, in place, and keep its id. Do not write a second decision on the same subject (D-0042). Once a decision is on the main branch, an amendment of its `## Decision` section records the day in its `amended` key, is named under "Decisions amended" in the description, and every gate that enforces the decision is proven again. The gates `amended-decisions` and `knowledge-check` refuse an amendment that is not. A decision that reached the main branch is never deleted or renumbered. To run `amended-decisions` locally, put in `BASE_REVISION` the tip of the branch your pull request targets: `origin/main`, or the lower branch of a stack. CI gives it `github.event.pull_request.base.sha`, the base commit GitHub records for the pull request. An older fork point gives the same answer once your branch has merged main, except for a decision that the main branch added after that point and that your branch deletes: only the tip of the target branch shows that removal.

The code carries no comments (D-0023): put what a comment would say into a name, a function or a test.

## Rules that no gate enforces yet

- Work from a ticket in `docs/tickets`. Change its `status` in the same pull request as the work, and set `needs-human` when you cannot go further without a ruling (D-0012). Create a ticket with `soroe ticket new` or the MCP tool `open_ticket`, and change its status with `soroe ticket status` or `change_ticket_status`: do not edit the front matter of a ticket yourself.
- Design in this order: domain-driven design, then SOLID, then a design pattern when a problem calls for one (D-0026). Model the domain before you write input or output.
- Write everything in English (D-0015).
- Never turn something you inferred into an `accepted` decision. Propose it with `status: proposed` and `origin: inferred`, and let an owner rule (D-0008).
- A choice made in a conversation does not exist until it is a file in `docs/decisions/`.
- Before you pin or add a tool, a CI action or a dependency, look up its latest stable release. Do not trust the version you remember or the one already installed (D-0025).
- Do not write again what a well-kept library does better. Before you add a crate, compare the alternatives, writing the code here being one of them, and record the choice in a decision that names the crate. The gate `decided-crates` refuses a crate that no decision names (D-0020).
- Whether two decisions cover the same subject is a matter for review (D-0042).
- Do not write by hand a document that describes the present: the code and its tests are the present, and such a document is generated from them. Write a decision for the why, and date what is history: a discussion, a brainstorm, a drawing (D-0048).
- Keep an artefact as text made with an existing tool, such as Markdown, Mermaid, HTML or the JSON of Excalidraw. The gate `text-only` refuses a binary file and embedded base64 data (D-0049).

## Layout

| Path | Holds |
| --- | --- |
| `crates/soroe-core/src/domain` | The model and its integrity rules. No input or output |
| `crates/soroe-core/src/application` | The use cases and the ports they need |
| `crates/soroe-core/src/infrastructure` | The adapters behind the ports, such as the knowledge files |
| `crates/soroe-mcp` | The MCP server: JSON-RPC framing, the protocol, and the tools. It reaches knowledge through the application only |
| `crates/soroe-ui` | The local page of `soroe ui`: HTTP, routing and views kept apart. It reaches knowledge through the application only and writes nothing |
| `crates/soroe-hooks` | The hooks of harnesses, Claude Code first: the input, the output and the settings file of the hook, and the wording of a delivery. It reaches knowledge through the application only and names no input or output |
| `crates/soroe-cli` | The `soroe` command: arguments (`clap`, D-0044), presentation, and `main.rs` where the adapters are chosen, also for `soroe mcp`, `soroe ui` and `soroe hook` |
| `docs/decisions`, `docs/scopes`, `docs/gates` | The knowledge files that soroe reads. Their format is in `docs/README.md` |
| `docs/tickets` | The work to do, one file per ticket. `cargo run --package soroe-cli -- board` lists it |
| `docs/*.md` | Thesis, architecture, roadmap, positioning, glossary, open questions |
