# soroe

soroe (揃え, "to bring into alignment", said so-ro-eh) is a control plane for software development with AI agents. It makes sure that what a team decided reaches every agent, whatever harness runs it, and checks that it is followed.

It sits above git and the harnesses you already use. It does not store code and it does not run agents.

## Status

Early. The repository holds the project's knowledge in the format soroe reads, and a first command that checks it. Nothing here is ready for use on another project yet.

```sh
cargo run --package soroe-cli -- check   # check the knowledge files under docs/
cargo run --package soroe-cli -- gates   # list the gates and when each was last seen failing
cargo run --package soroe-cli -- board   # list the tickets by status
cargo run --package soroe-cli -- --help   # every command, and `soroe help <command>` for one
```

The toolchain is pinned in `rust-toolchain.toml`, and rustup installs it on first use.

## Why

Every team has a wiki, and none is aligned because of it. Centralisation is satisfied when whoever searches finds. Alignment is satisfied when whoever did not search still acts correctly. Agents make the gap wider: each one takes dozens of small decisions per session, at machine speed, while review stays at human speed.

soroe treats the decision as the unit, not the document. A decision has a scope, an owner, an origin and, where possible, a deterministic check that enforces it.

## Read more

| | |
| --- | --- |
| [Thesis](docs/thesis.md) | The problem and the nine needs |
| [Architecture](docs/architecture.md) | The core, the storage in git, the surfaces |
| [Roadmap](docs/roadmap.md) | Six steps, and what comes before any code |
| [Decisions](docs/decisions) | What has been decided, one file each |
| [Documentation map](docs/README.md) | Where everything lives and which source rules |

## Contributing

soroe is its own first client: this repository follows the conventions that soroe enforces. Start with [AGENTS.md](AGENTS.md), which is written for agents and reads just as well for people.

## Licence

No licence has been chosen yet. Until one is, the code is published for reading only.
