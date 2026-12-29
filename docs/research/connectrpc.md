---
date: 2026-12-28
sources:
  - https://connectrpc.com
  - https://github.com/connectrpc/connect-rust
---

# ConnectRPC

- Site: https://connectrpc.com. Calls that are described in protobuf and sent as plain HTTP, with
  JSON or binary. The same server also speaks gRPC.
- Read and tested 2026-12-28 with a small throwaway program: axum 0.8, `connectrpc` 0.10.0,
  `buffa` 0.9.2, buf 1.76.0.

## Protocol

- A call is `POST /<package>.<Service>/<Method>` with a JSON body. Any HTTP client can do it.
- A method marked `NO_SIDE_EFFECTS` also works with `GET`, with the message in the address.
- Errors are `{ "code": "not_found", "message": "..." }` with a fitting HTTP status.

## Rust

- [`connectrpc`](https://github.com/connectrpc/connect-rust) is the project's own library. Not
  yet 1.0: twelve releases from May to December 2026. It says that it passes the full
  conformance suite. 3.8 million downloads in the last 90 days.
- It is a Tower service, so it runs inside an axum server beside normal routes.
- The code is generated at build time from the file that `buf build` makes.
- A new build after an edit took 0.3 s in the test.
- `connectrpc` 0.10 needs `buffa` 0.9. With `buffa` 0.10 the build fails with many errors.

## Behavior to know

- **A misspelled field is ignored.** `{"filtr": "x"}` gave all songs, with status 200. We found no
  setting to refuse it. A layer in front could check the names against the schema. Not tested.
- **Zero, false and empty text are left out of JSON** if the schema has no presence, as in `proto3` without
  `optional`. With edition 2023 they are there, see [Zero and not set](#zero-and-not-set).
- JSON names are `lowerCamelCase` in answers. Requests can use both forms.
- A wrong type gives a clear error with the place of the mistake.

## Web page

- [Connect-Query](https://github.com/connectrpc/connect-query-es) makes typed calls for TanStack
  Query from the same schema. Not tested.

## OpenAPI

- [`protoc-gen-connect-openapi`](https://github.com/connectrpc/protoc-gen-connect-openapi) writes
  an OpenAPI 3.1 file with our comments in it. Tested.

## Error details, 2026-12-28

- Method: a test server with `connectrpc` 0.10 that answers with a `google.rpc.BadRequest`, called
  with `curl`.
- Each detail has a `type`, a `value` in base64, and an optional `debug` with the same as JSON. The
  server must fill in `debug` itself. Then `curl` shows it in the answer.

## Names and mistakes in JSON

Tested on 2026-12-28 with our schema: `buffa` 0.9 as the server has it, and protobuf-es with its default
settings.

| In the request                             | `buffa`                                  | protobuf-es         |
| ------------------------------------------ | ---------------------------------------- | ------------------- |
| `orderBy` or `order_by` as a field         | Both work                                | Both work           |
| `orderby`, a field that is not there       | **Ignored without a word**               | Error with the name |
| `"updateMask": "display_name"`             | Error: must be `lowerCamelCase`          | Error: the same     |
| A wrong value of an enum, such as `editor` | Error that does not say which values fit | Not tested          |

- Answers have `lowerCamelCase`. That is the standard of protobuf, and AEP-140 wants `snake_case`.
- `order_by` and `filter` are plain text for both libraries, so they check nothing in them.
- `buf convert` also ignores an unknown field.

## Zero and not set

Tested on 2026-12-28 with our schema in edition 2023, with `buffa` and protobuf-es. Both gave the same, as JSON
and after a trip through the binary form.

| In                                    | Out                            |
| ------------------------------------- | ------------------------------ |
| `{"stats": {"crossoverCount": 0}}`    | The same                       |
| `{"stats": {}}`                       | The same                       |
| `{"stats": {"crossoverCount": null}}` | `{"stats": {}}`                |
| `{"entries": []}`, a list             | `{}`: a list has no difference |

In CEL (crate `cel` 0.16), a `null` works with `==` and `!=`, but `null < 5` is an error. So the server must
handle `<` and `>` itself for fields that are not set.

## Access by an option of the method

Tested on 2026-12-28 with `connectrpc` 0.10, `buffa-descriptor` 0.9 and our schema: 28 calls over HTTP with JSON, against
methods that always answer. Not tested: the binary format, streams, and a real database.

- An `Interceptor` has two steps. `intercept_head` runs before the body is read, and can refuse the call and hand on who
  calls. `intercept_unary` can read the body.
- The options of a method are not in the generated code, but in the descriptors of the schema. The server reads them
  once when it starts.
- With the descriptor of the request, one function finds the paths in all requests, also in a batch.

## One step before all methods

Tested on 2026-12-28 with `connectrpc` 0.10, `protovalidate-buffa` 0.9.3, our schema and `LibraryService`, 8 calls over HTTP with
JSON.

- `intercept_unary` can check the names, drop fields that are output only, compare the paths, run the rules, and hand on a
  new body. The method then gets the generated type. All mistakes came in one error.
- The rules need the generated type, so the step has a table with one line for each request. All 84 methods were found in it.
- It took less than 1 ms for each call in a debug build, and 4 ms at start.
- A wrong type, such as a number for a path, gives a message of the library without the name of the field. We must write our own.
- `#[connect_impl]` of `protovalidate-buffa` runs only the rules, at the start of each method.
