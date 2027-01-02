---
status: accepted
date: 2027-01-02
---

# ADR-0054: One pull request for all updates

## Context

- Grooverr is built from Rust, TypeScript and Go libraries. Nobody looked for updates, and alerts of known faults stayed open.
- A pull request for each library would be many each week. Each one runs the checks, and each merge is a release ([ADR-0018](0018-deployment.md)).

## Decision

- **One project for each language:** the Cargo workspace at the top, `web/package.json`, and `tools/go.mod`. New code goes into one of them, and not into a
  new project with libraries of its own.
- **Each Go tool is a folder in `tools/`,** and all share that `go.mod`. It is not at the top of the repo, because Go would then also search the folders of the web page and of Rust.
- **Dependabot opens one pull request a month with all updates,** of the three languages and of the actions of CI. Its file is `.github/dependabot.yml`.
- **A known fault does not wait for it.** It gets a pull request at once, one for each language, because GitHub cannot join those.
- **A new version waits for three days,** so that others find the bad ones first. Dependabot does this by itself, except for a known fault. Who updates by hand does the same.
- **Some go up by hand,** because they need more than another number:
  - DeadSync and what belongs to it, all from one commit ([ADR-0007](0007-build-on-deadsync.md)).
  - What makes code from the schema: `buffa`, `connectrpc` and `protovalidate-buffa` with their plugins in `mise.toml`, and `@bufbuild/*`. Then run `mise run generate`.
  - The tools in `mise.toml`, which Dependabot does not read, and the version of Rust.
- **A library that asks for an exact version with a known fault gets another one** in `overrides` of `web/pnpm-workspace.yaml`, until it asks for a good one itself.

## Alternatives considered

### Renovate

- It also reads `mise.toml`, and can join updates in more ways. But it is one more app with rights to the repo, and GitHub has Dependabot already.

### A pull request each week

- Known faults come at once anyway, so it only brings more releases.

## Consequences

- If one update breaks a check, the whole pull request waits until somebody corrects it, or names that library under `ignore`.
- What goes up by hand can get old, because nothing says that there is a new version.
