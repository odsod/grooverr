---
date: 2026-12-28
sources:
  - https://google.aip.dev
---

# Google AIP: batch methods

- Date: 2026-12-28
- Version: `aip-dev/google.aip.dev`, AIP-144, 193, 231, 233, 234 and 235 as of that day. The part on
  partial success is from 2025-03-06.
- Method: read the source files. Only the batch rules, because AEP comes from AIP but its own pages
  for batch create, update and delete (AEP-233 to 235) are empty.

## Rules

- A batch method goes with a single one: `CreateBook` and `BatchCreateBooks`.
- **Create and update** take `parent` and `requests`, a list of the requests of the single method.
  The parent in each can be empty. If it is there, it must be the same.
- **Delete** takes `parent` and `names`, a list of what to delete. No filter.
- The comment says how many are allowed. The examples have 1000.
- **All or nothing, or partial success:** choose by how hard it is to undo half of the work, and by
  what the user wants from a large batch with one bad entry.
- **A call that answers at once must be all or nothing.** Partial success is only for long-running
  operations. The reason: clients read an OK as "all done", so adding it later breaks them.
- **Partial success** is a `map<int32, google.rpc.Status> failed_requests` in the metadata of the
  operation. The key is the position in `requests`. The value is the error of the single method.
- If all fail, the operation itself fails with `ABORTED`.
- AIP rejects a list of failures that repeats the request, and a list without positions.

## Add and Remove (AIP-144)

- For entries of a list inside a resource: `AddAuthor` and `RemoveAuthor`, in the singular. The answer
  is the resource.
- Something that is there already gives `ALREADY_EXISTS`, and something that is not gives `NOT_FOUND`.
- If that is too narrow, make the entries resources of their own.

## Resources that are built in the background

Read on 2026-12-28 in [AIP-128](https://google.aip.dev/128). AEP has no copy of it that we found.

- "Declarative": a user says the outcome, and the server or a tool finds the steps from the difference.
- If this takes more than a few seconds, the resource should have `bool reconciling`. It is true while the
  server works to make the current state the same as the wanted one, whoever caused the difference.
- A Get returns the current state, not the wanted one.
- It also asks for an `etag`, and for no custom methods.
