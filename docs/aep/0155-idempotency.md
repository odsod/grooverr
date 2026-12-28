# Idempotency

It is sometimes useful for an API to have a unique, customer-provided
identifier for particular requests. This can be useful for several purposes,
such as:

- De-duplicating requests from parallel processes
- Ensuring the safety of retries
- Auditing

The purpose of idempotency keys is to provide idempotency guarantees: allowing
the same request to be issued more than once without subsequent calls having
any effect. In the event of a network failure, the client can retry the
request, and the server can detect duplication and ensure that the request is
only processed once.

## Guidance

APIs **may** add a `aep.api.IdempotencyKey idempotency_key` parameter to
request messages (including those of standard methods) in order to uniquely
identify particular requests. API servers **must not** execute requests with
the same `idempotency_key` more than once.

```proto
message CreateBookRequest {
  // The parent resource where this book will be created.
  // Format: publishers/{publisher_id}
  string parent = 1 [
    (aep.api.field_info) = { resource_reference: [ "library.example.com/book" ], field_behavior: [ FIELD_BEHAVIOR_REQUIRED ] }
  ];

  // The book to create.
  Book book = 2 [(google.api.field_behavior) = REQUIRED];

  // This request is only idempotent if `idempotency_key` is provided.
  //
  // This key will be honored for at least one hour after the first time it is
  // seen by the server.
  //
  // The key is restricted to 36 ASCII characters. A random UUID is recommended.
  aep.api.IdempotencyKey idempotency_key = 3 [
      (aep.api.field_info).minimum_lifetime = { seconds: 3600 }
  ];
}
```

- `aep.api.IdempotencyKey` has a `key` and a `first_sent`
  timestamp.

  - `key` is simply a unique identifier.

- Providing an idempotency key **must** guarantee idempotency.

  - If a duplicate request is detected, the server **must** return one of:

    - A response equivalent to the response for the previously successful
      request, because the client most likely did not receive the previous
      response.
    - An error indicating that the `first_sent` field of the idempotency key is
      invalid or cannot be honored (expired, in the future, or differs from a
      previous `first_sent` value with the same `key`).
    - An error, if returning an equivalent response is not possible.

      For example, if a resource was created, then deleted, and then a
      duplicate request to create the resource is received, the server **may**
      return an error if returning the previously created resource is not
      possible.

  - APIs **should** honor idempotency keys for at least an hour.
    - When using protocol buffers, idempotency keys that are UUIDs **must** be
      annotated with a minimum lifetime using the extension
      `(aep.api.field_info).minimum_lifetime`.

- The `idempotency_key` field **must** be provided on the request message to
  which it applies (and it **must not** be a field on resources themselves).

  - The `first_sent` field can be used by API servers to determine if a key is
    expired. API servers **must** reject requests with expired keys, and
    **must** reject requests with keys that are in the future. When feasible,
    API servers **should** reject requests that use the same `key` but have a
    different `first_sent` timestamp.
  - The `key` field **must** be able to be a UUID, and **may** allow UUIDs to
    be the only valid format. The format restrictions for idempotency keys
    **must** be documented.

- Idempotency keys **should** be optional.
