# Glossary

One meaning per term, used the same way in the code and in the documents.

| Term | Definition |
| --- | --- |
| Harness | A tool that runs a coding agent, such as Claude Code, Codex, OpenCode or Cursor |
| MCP | The Model Context Protocol, through which a harness lets its agent call the tools of a server. `soroe mcp` is such a server |
| Tool | In MCP, a named operation that an agent can call, with a description and a schema of its arguments. A tool that fails in a way the agent can correct answers with a result marked as an error |
| Protocol revision | A dated version of MCP, such as `2026-07-28`. A stateless revision names itself on every request, an older one is agreed once by the `initialize` handshake. A dual-era server serves both |
| Control plane | The layer that decides and verifies, without storing or executing itself |
| Knowledge | What a team wants its people and agents to act on: preferences, facts, procedures, decisions |
| Scope | The area where a piece of knowledge applies, with its owners and its paths in the repository |
| Owner | A person with authority to validate knowledge in a scope |
| Path pattern | One entry of the `paths` of a scope, such as `crates/**/*.rs`, in the syntax that `docs/README.md` states |
| Context | For a path in the repository, the scopes it belongs to, each before the scope it inherits from, and the decisions in force in each. Not to be confused with a bounded context, which is a kind of scope |
| Decision | A choice validated by the authority of a scope, with a rationale and, where possible, a form that can be checked |
| Origin | Where a piece of knowledge comes from: stated by a person, observed in practice, or inferred by an agent |
| Candidate | Captured knowledge, waiting for review |
| Promotion | The move of a candidate into team memory after review |
| Gate | A deterministic check whose failure blocks a step |
| Proof | The trace that a gate has failed at least once on a known violation |
| Delivery canary | A marker that verifies what a harness really loaded |
| Journal | The sequence of a project's immutable events, append-only |
| Projection | A view computed from the journal: board, search, graph |
| Conversation | The one place where a project's people and agents talk. It splits along scopes only |
| Thread | A unit of work on one subject, with its exchanges, its artefacts and its state |
| Exploration | Several threads declared as alternatives of one question. One is kept, the others are abandoned with their reason |
| Ticket | A piece of work to do, kept as a Markdown file that soroe reads and writes |
| Intent record | The distillate of a piece of work: the problem targeted, the options discarded, the decisions applied. A pull request carries it in five sections, and `soroe intent` checks that each has content |
| Mirror | A one-way sync, per field, with a tool already in place |
| Push, pull | Context arrives without being sought, or the agent has to go and get it |
| Hook | A command that a harness runs at a point of its life cycle, such as after a tool call, with a JSON input. `soroe hook claude-code` is such a command |
| Session | One conversation in a harness, named by the id the harness gives it. A session has a main agent and may start subagents, each with a context of its own. soroe remembers per agent of a session and per repository which decisions it has given |
| Delivery | The decisions in force for an edited file that an agent of a session had not been given yet in that repository, handed to it at once: as many in full as fit, the others announced for a later edit. A decision counts as given once its text was shown, or once it was named with where to read it because its text can never fit. It is given again to the main agent after a compaction or `/clear` |
| Git ref | A named pointer in a repository. Dedicated refs live outside the code branches |
| Trailer | A `Key: value` line at the end of a commit message, such as `Co-Authored-By:`. soroe adds `Soroe-Session:` to name the session that made a commit |
| Session reference | The harness and the id of a session, such as `claude-code:abc123`. `SOROE_SESSION` holds it for the commands of a session, and the trailer `Soroe-Session` carries it into a commit |
| Git hook | A program that git runs at a point of a command, such as `prepare-commit-msg` before the message of a commit is edited. `soroe hook install git` installs one |
| Set-aside hook | The `prepare-commit-msg` that was in place before soroe installed its own, kept as `prepare-commit-msg.before-soroe` in the same directory and run first by soroe's hook |
| Violation | An integrity rule broken by an item of knowledge, before anyone knows where that item is written |
| Finding | One problem reported by `soroe check`, with its file and line |
| Local page | The read-only page that `soroe ui` serves on `127.0.0.1`, which shows the knowledge of a repository in a browser |
| Loopback interface | The network interface that only programs on the same machine can reach, at the address `127.0.0.1` |
| DNS rebinding | An attack in which a website makes its own name point at `127.0.0.1`, so that the browser lets it read a local server. Checking the `Host` header stops it |
| Port | What a use case needs from the outside, stated as an interface that the use case owns |
| Adapter | The code that fulfils a port with a real technology, such as files on disk |
