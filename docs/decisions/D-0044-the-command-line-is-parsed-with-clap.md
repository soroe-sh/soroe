---
id: D-0044
title: "The command line is parsed with clap, through its builder"
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0044: The command line is parsed with clap, through its builder

## Decision

`soroe-cli` reads its arguments with the crate `clap`, through its builder interface, with its default features and `string`. The `derive` feature is not used. `clap` gives the help of every command and subcommand, `soroe help <command>`, the suggestion on a mistyped command or option, and the refusal of a malformed command line with exit code 2.

No other crate of the workspace depends on `clap`. The parsed arguments become the `Command` value of `soroe-cli` before anything else reads them, so nothing beyond the parser knows the library.

Shell completions, when they are built, come from the companion crate `clap_complete`.

## Why

The owner of the cross-cutting scope asked for a command line inspired by git, powerful and pleasant to use, and D-0020 asks to compare the alternatives. They were compared on 2026-12-21, at their latest stable versions, with a clean release build on the same machine.

| Alternative | Crates it brings | Procedural macros | Clean build | Help per subcommand | Suggestions | Completions |
| --- | --- | --- | --- | --- | --- | --- |
| `clap` 4.6.10, builder | 15, four for Windows only | none | 8.6 s | yes | yes | five shells, with `clap_complete` |
| `clap` 4.6.10, derive | 21, four for Windows only | 3 | 5.8 s | yes | yes | the same |
| `bpaf` 0.9.29, combinators | 1 | none | 1.6 s | yes | yes | built in, dynamic |
| `argh` 0.1.19 | 13 | 4 | 5.3 s | plain | optional | none |
| `lexopt` 0.3.2 | 1 | none | 0.4 s | to write here | to write here | to write here |
| `pico-args` 0.5.0 | 1 | none | 0.3 s | to write here | to write here | to write here |
| The parser written here | none | none | none | no | no | no |

`clap` is kept because it is what the request describes and what most people and agents already know: it is the parser of cargo, it has several maintainers, and its version 4 has been stable since 2022. A person who knows one `clap` tool knows how soroe answers `--help` and a mistyped word. Its cost is the largest of the table, fifteen crates in `Cargo.lock`, of which `anstyle-wincon`, `once_cell_polyfill`, `windows-link` and `windows-sys` are built for Windows only, and about 400 KB in the binary by published measures, and it is paid in one crate of the workspace.

`bpaf` is the serious alternative, lighter by far for nearly the same features. It was not kept because it has one maintainer and no version 1 yet, and because its combinator style is known to few, which matters in a code base that agents write. It is the one to look at again if the weight of `clap` becomes a problem.

`argh` has plainer help and no completions, and only a derive interface. `lexopt` and `pico-args` split the words and leave the help, the suggestions and the completions to write here, which is the wheel D-0020 says not to make again. A parser written here was tried first: it grew to about a thousand lines and had none of the three.

The `string` feature, which adds no crate, lets the help name the ticket statuses that the domain lists, instead of a second list written in the grammar.

The builder is used and not the derive for two reasons. The derive brings procedural macros and six more crates, as D-0036 already avoided for JSON. And the derive takes its help texts from documentation comments, which D-0023 forbids.

## Check

`crates/soroe-cli/src/grammar.rs` holds the command tree, and `arguments.rs` turns what `clap` matched into the `Command` value, and the value parsers of the tree call the constructors of the domain, so that the refusal of the domain reaches the user. Two unit tests run `debug_assert` on the tree and fail when a command has no `about` or an argument has no help, so that a command cannot ship without help. The tests in `crates/soroe-cli/tests/cli.rs` check that every command and subcommand answers `--help` with exit code 0 on standard output, that `soroe help ticket new` works, that a mistyped command exits with 2 and a suggestion, and that both hook commands exit with 0 and get every word that follows them, `--help` included, because they are recognised before `clap` reads the line. A unit test of the tree checks that no option of a command is taken as the value of another option of it, and another that an unknown subcommand shows the valid ones.

The gate `decided-crates` refuses any other crate that `soroe-cli` would depend on with no decision. The gate `layering` keeps `soroe-core` free of any crate. Nothing checks that the builder is used and not the derive, beyond the absence of the feature in `Cargo.toml`, which is a matter for review.
