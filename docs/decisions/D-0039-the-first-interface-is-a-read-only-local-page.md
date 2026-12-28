---
id: D-0039
title: The first interface is a read-only page served on the loopback interface
status: proposed
scope: cross-cutting
origin: inferred
date: 2026-12-21
---

# D-0039: The first interface is a read-only page served on the loopback interface

## Decision

The first interface of soroe for people is a page in the browser, served by `soroe ui` from the crate `soroe-ui`. It shows the board, each ticket, the decisions, each decision, the gates, the scopes and the problems that `soroe check` finds. It reads the knowledge through `soroe-core` again on every request, as the MCP server does, so a page is never older than the files, and it stores nothing beside git. It decides nothing: a rule, such as which decisions are in force in a scope or which gates enforce a decision, is a query of the domain, and the page only shows its answer. When the knowledge has problems, every page says so at the top and shows what could be read.

A local server is reachable by any program on the machine and by any website the user opens, so the page follows these rules:

- It listens on `127.0.0.1` only. There is no option to listen elsewhere. The default port is 7313, `--port 0` asks the system for a free one, and the address actually bound is printed on standard output as one line.
- It is read-only. It answers `GET` and `HEAD`. Another method written in capital letters, such as `POST`, gets `405` with `Allow: GET, HEAD`. A request line that this server cannot read gets `400`: a method that is not made of capital letters only, a target that does not start with `/`, such as `OPTIONS *` or a full URL, or a version other than HTTP/1.x. Nothing in `soroe-ui` writes to the repository.
- It answers only a request whose `Host` header names `127.0.0.1` or `localhost` with the bound port. Another host gets `421`, a missing one `400`. This stops a website from reading the answers through DNS rebinding.
- A request whose `Sec-Fetch-Site` header is `cross-site`, which a browser sends when another site makes the request, gets `403`, also for a link followed from another site. The text of the refusal says to type the address or to open it from a bookmark, since reloading repeats the refusal. A page on another port of the same host is `same-site` for the browser, so its request is served; it still cannot read the answer. A browser that does not send the header, and any program that is not a browser, is not stopped by this rule.
- Every text that comes from a knowledge file is escaped where it enters HTML, in element text and in attribute values.
- Every response carries a `Content-Security-Policy` that allows only the stylesheet and the icon the server serves itself and no script at all, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cache-Control: no-store`, `Cross-Origin-Resource-Policy: same-origin`, a `Content-Type` with its charset, and `Connection: close`.
- A client cannot hold the server for long: each connection has its own thread and one deadline for its request head, 5 seconds after the connection was accepted, however slowly the bytes arrive. Before each read, the time left becomes the read timeout, and when none is left the server stops reading. A client that sent nothing by then is closed without an answer, and one that sent part of a head gets `408`. The head is read up to 16 KiB. The answer must be taken within 10 seconds of the moment it is ready, and what the client still sends after it is read and thrown away for at most half a second and 64 KiB. So, besides the time it takes to read the knowledge and to build the page, a connection lasts at most about 16 seconds. At most 32 connections are served at once, and a connection beyond them is closed at once. Each connection is let go after its deadline, but a program on the same machine that keeps reconnecting can keep the 32 slots busy. This is a local page for one person, and that limit is accepted. One bad connection never ends the loop.
- The page needs no external resource of any kind and no JavaScript. The navigation collapses with a checkbox and CSS: on a wide screen a checkbox named "Collapse the navigation" narrows it, and on a narrow screen another named "Show the navigation" opens it, each hidden at the other width, so that the name read out is true at both widths. Without a script the state is not kept from one page to the next: every page load starts with the navigation open on a wide screen and closed on a narrow one, and this is accepted.

`soroe-ui` keeps three parts apart: HTTP (reading a request and writing a response), routing (which address shows what), and views (domain data to HTML). Each view is a `Page` that names its section and the addresses it answers, and a new one is added to the list beside the others.

## Why

The ticket T-0013 asks people to see the board, the decisions, the gates and the scopes without reading files. The architecture plans a desktop application for that. A page served by the `soroe` binary itself reaches the same readers with no new toolchain, no packaging, no signing and no third-party crate: the standard library has the network, and HTML is built from the domain. A desktop application can come later and show the same views, or wrap this page.

A server on the local machine is a known target: a website the user visits can send requests to `127.0.0.1`, and with DNS rebinding it can read the answers. Checking `Host`, refusing every method that could change something, escaping every text and forbidding scripts through the content security policy close the ways this page could be used against its user. Listening on the loopback interface only keeps the knowledge off the network, which a team can still share through git. soroe governs and does not host (D-0001): the page is a view of the repository, not a service.

## Check

The gate `layering` keeps `soroe-ui` from naming the infrastructure of `soroe-core` and from reading files by its own means. The unit tests of `soroe-ui` check the request parser, the `Host` check, the refused methods, the refusal of a request from another site, the safety headers, the deadline of a connection and the escaping of a title and a body that hold `<script>`, quotes and `&`. The test `crates/soroe-cli/tests/ui.rs` starts `soroe ui --port 0` and checks over a real connection that it listens on the loopback interface, serves every page, refuses a `POST`, a foreign `Host` and a request marked `cross-site`, lets go of a client that sends nothing, lets go within 7 seconds of 32 clients that each send one byte a second and then answers a normal request, and shows a changed file on the next request. Nothing checks that a new view escapes what it shows other than its own tests and review.
