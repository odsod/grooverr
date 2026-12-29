# ADR-0023: Protobuf schema and generated code

## Status

Proposed

## Date

2026-12-28

## Context

- The maintainer reviews interfaces, not every line of code. So the API needs a schema that is
  short to read and comes before the code.
- The server is in Rust and the web page in TypeScript. Both need the same types.
- [buf](../research/buf.md) checks schemas, and [Connect](../research/connectrpc.md) sends their
  calls as plain JSON over HTTP.

## Decision

**The API is written in protobuf. The code for the server and the web page is generated.**

### Files

```
buf.yaml                     rules for the schema
buf.gen.yaml                 what is generated, and where
proto/grooverr/v1/           the schema: package grooverr.v1
├── song.proto               one file for each resource
├── ...
├── song_service.proto       its calls (ADR-0022)
├── access.proto             who can call a method (ADR-0012)
├── error_reason.proto       why a call fails (ADR-0013)
└── problem.proto            what is wrong with a resource (ADR-0013)
crates/grooverr-proto/
├── src/lib.rs               makes the generated code a crate
└── src/gen/                 generated: messages, services, OpenAPI, and the descriptors with comments (ADR-0031)
web/src/gen/                 generated: messages and services
```

- `buf` needs the folders to match the package name.
- **One type at the top of each file,** a message or an enum, and the file has its name. Two things
  can be beside it:
  - an annotation or a rule that is about this type, such as `simfile_value` in `steps_type.proto` and `known_sync` in
    `sync.proto`;
  - the requests and responses of a service, in the file of the service.
- `rules.proto` has the rules that many files use ([ADR-0013](0013-api.md#rules-in-the-schema)), and no
  type.
- **A type that only one message uses is nested in it,** directly below the first field that has it. So
  a reader sees a field and its type together.
- **A rule on several fields,** an `option (buf.validate.message)`, is directly below the last field that it names, and
  below its nested type. The `aep.api.resource` option is about the whole message, so it is at the top.
- **Generated code is in git.** The repo builds with only Cargo and Node, an editor works in a
  fresh clone, and a search finds the types.
- `mise run generate` makes it again, in less than a second. `mise run check` does this too, and
  the gate in CI fails if the result differs from what is in git.
- `.gitattributes` marks the `gen/` folders as generated, so that GitHub folds them in a diff. The
  review is of the schema.
- Nobody edits a file in a `gen/` folder. After a merge conflict there, generate again.
- `mise` pins `buf` and its plugins. The plugins run on our own machine, not on a server of buf.

- Also generated: `google/rpc/error_details.proto`, for the errors in [ADR-0013](0013-api.md).

### Rust

- `connectrpc` for the calls and `buffa` for the messages. They run inside the `axum` server.
- The generated Rust types are used in the whole server, with no types of our own that repeat them
  ([ADR-0016](0016-code-structure.md)).

### TypeScript

- `protobuf-es`, the library that Connect is built on, with Connect-Query for TanStack Query.

### Checks

- `buf lint` with the rules `STANDARD` and `COMMENTS` and the AEP plugin. A rule that does not fit is
  turned off in `buf.yaml` with the reason. For one file only, `ignore_only`
  says so there too. A comment in the schema cannot turn off a rule.
- **Our own conventions are lint rules too,** in a small plugin for buf in
  [`tools/buf-plugin-grooverr`](../../tools/buf-plugin-grooverr/README.md). Its README says for each convention
  which rule checks it, or why none can.
  - A convention becomes a rule if a machine can decide it, no rule of buf or AEP has it, and it needs no
    exceptions.
  - **Nobody can ignore one of our rules.** If it does not fit, the rule or the schema is wrong, so we correct that.
  - Each message says what to do, because an agent reads it.
  - A rule on a comment checks that a part is there, and not how it is written.
- **The plugin is in Go,** because buf has a library for plugins only in Go
  ([research](../research/buf-plugins.md)). `buf lint` starts it with `go run`, so nobody installs it. Go is only
  for this tool: the server is in Rust ([ADR-0011](0011-rust.md)).
- When the project is stable, `buf breaking` compares with the last release.

## Alternatives considered

### One package for each subdomain

- Such as `grooverr.catalog.v1`. The cut would be clean: the parts share only types such as `StepsType`,
  and the files would be easier to survey. But a caller must then know that songs are in `catalog` and
  scores in `players`. With one package, the address of each call follows from the name of its resource.

### Scripts with `jq` for our conventions

- No program to keep. But a script has no line numbers and no exception beside a field, and five of them are hard
  to read. We had two, and the plugin has replaced them.

### The plugin in Rust, or as WebAssembly

- Rust has no library for it, so we would write the protocol of buf ourselves. A WebAssembly file is 20 MB in git
  or one more build step, and it was slower.

### OpenAPI generated from the Rust code

- One step less, but the schema comes after the code, and a change that breaks clients is harder
  to find. An OpenAPI file is still generated, for tools that want one.

### Generated code outside git

- Smaller diffs and no conflicts in it, but nothing builds before the generator has run, and tools
  that skip ignored files do not find the types.

### `protobuf-ts` in the web page

- Another library with a similar name. Connect does not use it.

### Generate in `build.rs`

- Cargo then does it by itself, but only for Rust. The web page would need a second way.

## Consequences

- The generated Rust code is many times longer than the schema, so each change of the schema gives
  a long diff.
- Only a person who changes the schema needs `buf` and its plugins.
- `connectrpc` is not yet 1.0. We pin it together with the version of `buffa` that it needs. The
  schema does not depend on it.
