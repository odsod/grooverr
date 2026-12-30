---
status: accepted
date: 2026-12-30
---

# ADR-0041: Only the checks that a change needs

## Context

- CI runs all checks for each change. So a change of a document compiles the server and runs the flows of the page.
- Each merge into `main` was a release, also when nothing in Grooverr had changed.

## Decision

### A check says which files it reads

- **Each check in `mise.toml` has `sources`,** and CI runs those that a change touches, with `mise run --affected`. There is no list of paths in the workflow.
- **The lists are wide:** whole folders, and also what is built in or read by a test, such as `guides/` in the server. A check with a missing file would be left out when
  it is needed.
- A check without `sources` runs for each change, and a change of `mise.toml` or of the workflow runs all.
- **`outputs = []` on each,** so that mise never leaves a check out on a developer computer because its files look the same.
- For a pull request, CI names the checks, and not the group `build`: mise runs all of a group, or nothing.

### A check gets what it needs when it runs

- **Each tool is `lazy` in `mise.toml`:** mise installs it when something runs it for the first time. So a change of a document gets three tools, and no check has a list of them.
- **Tools come as ready-made files where their makers have them.** Only the AEP plugin of `buf` is compiled, for a change of the schema. So CI has no cache of tools that can be
  old or missing.
- **What mise cannot install is a task that the check depends on,** such as the crates of DeadSync. CI needs no steps for it.
- Only the compiled Rust code has a cache. CI gets it if a check that runs needs it.

### The logic is in mise, and not in the workflows

- **A workflow has only what GitHub must do:** the computers, the rights, the login, the files between jobs and the cache. All else is a task, which a developer can read and run too.
- **`build.yaml` is one job, `ci`,** for pull requests and for the release. It is the check that a pull request must pass.
- **`release.yaml` runs for each merge into `main`:** first `build.yaml`, then the images, then the release, all of the same commit and with one version.
- **A pull request builds the image only if the `Dockerfile` changes,** and only for amd64.

### On a developer computer nothing changes

- The commands of [ADR-0017](0017-feedback-loop.md#four-commands) stay. `mise run build` runs everything.

### Documents have a check

- Their form, and the links between them. It is part of `mise run build`.

### A release needs a change in Grooverr

- **Documents are `docs/` and the Markdown files at the top of the repo.** `guides/` is not, because the server contains it.
- **A merge with only documents makes no image and no release.** Each other merge does, and runs all checks.
- **On `main`, a change is all since the last release,** and not only the last merge. A merge can take the place of one that waits, or follow one that failed. Then the
  code of that one still gets its checks and its release.

## Alternatives considered

### Paths in the workflow

- GitHub can leave a workflow out by path. But a check that must pass then never comes, and the lists are far from the checks.

### A `mise.toml` for each part of the repo

- mise then picks whole parts. But our checks cross the parts: the flows of the page need the server too. It is worth it for many parts with tools of their own.

### A script that plans what CI does

- We had one. It held a second list of paths and of what each check needs, and all tools were installed before it ran.

### Only the tests that a change touches

- It saves more, and needs scripts of our own that can be wrong. All tests of the server take seconds.

## Consequences

- A list of `sources` that lacks a file can let a fault into a pull request. The merge into `main` runs all checks, and finds it before the release.
- A new check needs its `sources`, or it runs each time.
- A new library can break the image without a change of the `Dockerfile`. The merge into `main` finds it, and then there is no release.
- A new tool needs `lazy`, or each check waits for it.
