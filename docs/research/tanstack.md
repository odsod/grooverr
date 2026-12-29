---
date: 2026-12-28
sources:
  - https://tanstack.com
---

# TanStack

- Site: https://tanstack.com. A family of TypeScript libraries, all MIT.
- Checked 2026-12-28 in the npm registry and in the documentation in the repos. Nothing
  was run.

| Library | npm package               | Version  | State                          |
| ------- | ------------------------- | -------- | ------------------------------ |
| Router  | `@tanstack/react-router`  | 1.172.1  | Stable                         |
| Start   | `@tanstack/react-start`   | 1.170.3  | Stable                         |
| Query   | `@tanstack/react-query`   | 5.109.0  | Stable                         |
| Table   | `@tanstack/react-table`   | 9.3.8    | Stable                         |
| Virtual | `@tanstack/react-virtual` | 3.15.4   | Stable                         |
| Hotkeys | `@tanstack/react-hotkeys` | 1.1.0    | Stable. First release: 2026-02 |
| Form    | `@tanstack/react-form`    | 1.33.6   | Stable                         |
| DB      | `@tanstack/react-db`      | 1.0.0-rc | Release candidate              |

## Router and Start

- Start is a full-stack framework on top of Router. It adds rendering on the server,
  server functions and API routes. All of these need a JavaScript server.
- Start has an SPA mode that builds static files without that server.
- Its own documentation says to consider Router alone if you know that you need none of
  the server features.

## Hotkeys

- Shortcuts with types, such as `Mod+S`, where `Mod` is Cmd or Ctrl.
- Sequences of keys, scopes, and helpers for a list of all shortcuts.
- Handles text fields, and different keyboard layouts and browsers.
