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
- **Zero, false and empty text are left out of JSON**, as protobuf's JSON rules say. A field that
  is `optional` in the schema can show the difference. Not tested.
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
