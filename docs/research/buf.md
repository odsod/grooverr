---
date: 2026-12-28
sources:
  - https://buf.build
---

# buf

- Site: https://buf.build. Tools for protobuf schemas.
- Tested 2026-12-28 with version 1.76.0. All of the below runs on one's own machine without an
  account.

| Command        | Does                                                             |
| -------------- | ---------------------------------------------------------------- |
| `buf lint`     | Checks names, structure and comments. Plugins can add rules      |
| `buf breaking` | Compares with an older schema, and names each change that breaks |
| `buf format`   | One layout for all files                                         |
| `buf generate` | Makes code and documents with plugins                            |
| `buf curl`     | Makes a call with the names from the schema                      |

- `buf breaking` with `WIRE_JSON` found a renamed field and a changed type, with file and line.
- `buf-plugin-aep` from the [AEP linter](https://github.com/aep-dev/aep-monorepo) runs inside
  `buf lint` and has about 160 rules. Some expect REST paths (`google.api.http`), and must be off
  for Connect.
- One rule of buf's `STANDARD` set disagrees with AEP: buf wants `GetSongResponse`, AEP wants the
  song itself.
- The registry of buf (BSR) is a service. We do not need it.

## Generated code for our first schema, 2026-12-28

- Method: `buf generate` with `protoc-gen-buffa` 0.9.2, `protoc-gen-connect-rust` 0.10.0 and
  `protoc-gen-es` 2.17.0, on the 884 lines of schema for Library and Players. Then `cargo check`
  and `tsc`.
- Rust: 38,500 lines, of which 20,200 are the `views` that read a message without a copy.
  TypeScript: 2,950 lines. Both compile. `cargo check` of the crate alone takes 0.5 s.
- `buf convert` ignores an unknown field in JSON, as Connect does.
- A field named `view` gives a warning in Rust, but works.

### After the change to resources, the same day

- 1,356 lines of schema in edition 2023, with the annotations of `buf.build/aep/api`. Rust: about
  50,000 lines. Both languages compile. `protoc-gen-es` needs `include_imports: true` for the
  annotations.
- Edition 2024 works with all the tools (tested on 2026-12-28): `buf` 1.76, the AEP plugin, `buffa`, `connectrpc`,
  protobuf-es and `protoc-gen-connect-openapi`. The generated Rust and OpenAPI are the same as with 2023.
- With edition 2023, `buf convert` keeps a zero that is set, such as `"songCount": 0`.
- The AEP linter 0.1.0 has two faults for us: it asks for a `parent` on collections without one, and
  for a timestamp in fields such as `length_seconds`. Both rules are off in `buf.yaml`.

## Descriptors with comments, 2026-12-29

- Method: `buf build proto --exclude-imports -o <file>` with our 56 files, then the same with one more line in a comment of
  `song_service.proto`.

| Form                                 | Size    | With gzip | Lines in the diff |
| ------------------------------------ | ------- | --------- | ----------------- |
| `.binpb`                             | 280 KB  | 92 KB     | Binary            |
| `.txtpb`                             | 1.39 MB | 133 KB    | 372               |
| `.txtpb` without the lines of `span` | 1.08 MB | 94 KB     | 2                 |
| `.json`                              | 605 KB  | 103 KB    | One long line     |

- `span` is the place in the `.proto` file, so a new line changes it for all that is below.
- Two runs on the same files give the same bytes.
- `protoc-gen-buffa` 0.9.2 removes the comments from the descriptors that it puts into the code. Its source says to use `buf build` to have them.
- The rules of protovalidate can be read from the options of a descriptor, with the types in `protovalidate_buffa::proto`. Read in the source, not run.
