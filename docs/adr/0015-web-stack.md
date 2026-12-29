---
status: accepted
date: 2026-12-28
---

# ADR-0015: Web stack

## Context

- The page is mostly used on a computer to plan, and must work on a phone too.
- It has long lists: a library of 10,000 songs with filters, sorting and keyboard
  control, and a chart preview beside it ([ADR-0014](0014-chart-preview.md)).
- The server is one Rust program ([ADR-0011](0011-rust.md)), and the page uses only the
  public API ([ADR-0013](0013-api.md)).
- Sonarr, Prowlarr and Seerr use React and TypeScript.

## Decision

**A single-page app in TypeScript and React, built with Vite to static files. The Rust
program contains the files and serves them.** There is no JavaScript server.

| For                  | Use                                                                                    |
| -------------------- | -------------------------------------------------------------------------------------- |
| Pages and addresses  | TanStack Router                                                                        |
| Data from the API    | TanStack Query, which also asks again for live data                                    |
| Song tables          | TanStack Table, with TanStack Virtual for long lists                                   |
| Keyboard             | TanStack Hotkeys                                                                       |
| API calls and types  | Connect-Query and `protobuf-es`, from our schema ([ADR-0023](0023-protobuf-schema.md)) |
| Style and components | Tailwind CSS and shadcn/ui                                                             |
| Components alone     | React Cosmos ([ADR-0032](0032-look.md))                                                |
| Chart preview        | Canvas and Web Audio, no library                                                       |

### Rules

- **State has one home.** Data from the server is in Query. Filters, sorting and the
  selected song are in the address, so that a view can be shared and the back button
  works. The rest is local to a component. No global store.
- **API types are generated, never written by hand.** The build fails if they do not
  match the server.
- **Every shortcut has a button.** The list of shortcuts is made from the code.
- The viewer of the chart preview knows nothing about React.
- One app and one set of components for computer and phone. The layout changes, not the
  functions.
- Nothing is loaded from other sites: no CDN, fonts or tracking.

### From the server to the browser

- **The program contains the files** (`rust-embed`). A debug build reads them from `web/dist`, so a change of the page needs no new program.
  Without the files the server still builds and its API works, but the page is an error that says how to make it.
- **An address that is no file and not of the API gives `index.html`,** because the page knows its own addresses.
- **The browser keeps each file whose name has a hash, for ever.** It asks for `index.html` each time, so a new version shows at once.
- **A `Content-Security-Policy` allows scripts, calls and pictures only from the server itself,** and no other site can show the page in a frame.
- **Long lists are loaded in pages of 500,** when a person comes near their end. The page shows how many there are from the start.
- While a person develops, Vite serves the page and sends the calls to a server. The browser sees one address, so logins work as they do later.

### Tools

- Source in `web/`. The same commands check it
  ([ADR-0017](0017-feedback-loop.md)): strict `tsc`, `oxlint`, `oxfmt`,
  unit tests with Vitest, and a few whole flows with Playwright on a computer and a
  phone screen.
- Playwright runs the real program, with the page that it contains, and songs that nobody has made.
- All versions are pinned by the lock file.

## Alternatives considered

### TanStack Start

- Its additions to Router are server rendering, server functions and API routes
  ([research](../research/tanstack.md)). They need a JavaScript server beside the Rust
  one, and would be a private way in beside the API. Its SPA mode avoids that, but then
  little is left that Router does not have.
- Start builds on Router, so a later change keeps the routes.

### Pages made by the Rust server, with htmx

- No second language. But the song table, the shortcuts and the preview need much code in
  the browser anyway.

### Rust in the browser, such as Leptos

- One language. Fewer ready components, and agents know React better.

### Next.js, as in Seerr

- Made for a JavaScript server.

## Consequences

- Two languages and two sets of tools in one repo.
- A developer needs Node to build. A user does not.
- Many small libraries that change often. Each update must pass the gate.
