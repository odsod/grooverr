---
date: 2026-12-28
sources:
  - https://protovalidate.com
---

# Protovalidate

Studied 2026-12-28. Rules in a protobuf schema for the values of its fields, from Buf.

- Site: https://protovalidate.com. Version 1.3.0 of 2026-12-04.
- A rule is an option on a field, a oneof or a message. There are standard rules, such as `required`, and
  own rules in CEL with an ID and a message.
- **Predefined rules** give a name to a rule that repeats. They extend messages such as `StringRules`.
- `buf lint` checks that the rules are valid and that the CEL compiles.
- In edition 2023, a rule is skipped if the field is not set. An empty text that a client sends is set, and
  so must fit the rule.
- A CEL rule on a message always runs. A field that is not set then reads as its default value, so the
  rule asks with `has()`.

## In Rust

| Library                | State                                | With `buffa`                                            |
| ---------------------- | ------------------------------------ | ------------------------------------------------------- |
| `protovalidate-buffa`  | 0.9.3 of 2026-12-23, one main author | Made for it. Writes plain Rust from the rules, also CEL |
| `prost-protovalidate`  | 0.7.1 of 2026-12-19                  | Made for `prost`, supports `buffa` too                  |
| `protovalidate` of Buf | Not released, in `protovalidate-py`  | Built on it. Own CEL rules need a C++ library           |

- The first two say that they pass the whole conformance test of protovalidate. We did not run it.
- `protovalidate-buffa` must follow each minor version of `buffa`. It has 0.9, and `buffa` 0.10 came on
  2026-12-25. Its part for `connectrpc` needs 0.9 and we use 0.10, so we leave that part out.
- For TypeScript there is `protovalidate-es` of Buf.

## Tried on our schema

- 28 requests, good and bad, with `protovalidate-buffa` 0.9.3 and its plugin 0.13.2. All gave what we
  expected, with named rules, CEL over a batch, oneofs and field masks.
- It gives all mistakes at once, each with its place, such as `requests[0].projection_song.song`.
- The messages of standard rules are weak, such as "value must satisfy int32.gte". Our own rules have
  their own message.
- An extension cannot have the name of a field in a message that uses it: `buf` then finds the field.
- Not tried: the check inside a server, and `protovalidate-es`.
