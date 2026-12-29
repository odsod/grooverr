---
date: 2026-12-28
sources:
  - https://aep.dev
  - https://github.com/aep-dev/aeps
---

# AEP

- Site: https://aep.dev. API Enhancement Proposals: an open design standard for APIs with
  resources, in OpenAPI or protobuf. It started from Google's AIPs (https://aip.dev).
- Read 2026-12-28 in the [source](https://github.com/aep-dev/aeps), commit `6f1a2a2`. The test
  below was a small throwaway program.

## What it sets

| Subject     | Rule                                                                              | AEP      |
| ----------- | --------------------------------------------------------------------------------- | -------- |
| Paths       | Plural collections and IDs in turn: `players/1/playlists/2`. `path` is the ID     | 122      |
| Methods     | Get, List, Create, Update (`PATCH`, merge patch), Delete                          | 131-135  |
| Actions     | `POST /things/{id}:verb`, only if no standard method fits                         | 136      |
| Fields      | `snake_case` in JSON. Older versions had `lowerCamelCase`                         | 140      |
| Times       | RFC 3339 in UTC, names such as `create_time`. Lengths such as `length_seconds`    | 142      |
| Slow work   | An operation that can be read, or a resource with a state                         | 151, 216 |
| Short lists | `view=BASIC` or `FULL`, or a list of fields. Google prefers `view`                | 157      |
| Pages       | `max_page_size`, `page_token`. Answer: `results`, `next_page_token`, `total_size` | 132, 158 |
| Filters     | One `filter` with an expression in CEL. A part of the language is allowed         | 160      |
| Errors      | RFC 9457 problem details                                                          | 193      |

- Tools of the project: a linter for OpenAPI, a command line, an MCP server, a Terraform
  provider and a web page that work with any API of this shape. We ran only the linter.
- The project is small: 85 stars, and one name on its list of adopters. AIP has 1,718 stars.

## With Rust

Tested with axum 0.8.9, utoipa 6.0.0, cel 0.16.1 and linter 0.5.3.

- **Filters work.** The parser of `cel` gives a tree and an error with the place of the mistake.
  About 60 lines turned `charts.exists(c, c.level >= 5) && !('p1' in played_by)` into SQL with
  bound values, and refused unknown fields.
- **Actions need a detour.** axum refuses the route `/playlists/{id}:add`. A route for
  `/playlists/{segment}` that splits at the last `:` works.
- **The linter reads the file from utoipa.** Of three errors, two were a `next_page_token` that
  could be null, and one the name of an operation. utoipa cannot write `x-aep-resource` in a
  schema, so a step after it must add that.
- We found no crate for AEP as a whole. `aip-160` has the older filter language of AIP, and about
  16,000 downloads. `cel` had 6 million in the last 90 days.

## Other standards that we looked at

- [JSON:API](https://jsonapi.org/format/) 1.1: puts fields inside `data`, `attributes` and
  `relationships`, and leaves the form of filters open. The newest `jsonapi` crate is from 2020.
- [Zalando's guidelines](https://opensource.zalando.com/restful-api-guidelines/): good general
  rules, also plural and `snake_case`. Filters are simple parameters.
