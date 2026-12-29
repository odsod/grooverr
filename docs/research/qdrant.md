---
date: 2026-12-28
sources:
  - https://github.com/qdrant/qdrant
---

# Qdrant

- Repo: https://github.com/qdrant/qdrant @ `59dc45d1` (read 2026-12-28: the folders, and the start of two files; nothing
  was run). A database for vectors: a Rust server with an API in protobuf.

## Shape

- `src/tonic/api/` has one file for each service, such as `points_api.rs` and `collections_api.rs`.
- Each file has one struct that implements the generated trait. It holds a shared `Dispatcher`, which does the work.
- A method first validates the request, and then calls the work.
- The work itself is in crates in `lib/`, such as `storage`, `collection` and `segment`. They are parts of the engine and
  do not follow the services.
