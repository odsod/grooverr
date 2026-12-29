---
status: accepted
date: 2026-12-28
---

# ADR-0027: From call to answer

## Context

- The API has 84 methods, and several agents write them. If each one solves names, rights, pages and errors in its own way,
  no two methods work the same.
- What a method must not forget should not be in the method.

## Decision

**All that is the same for every call is done once, before and after the method. The method has only what is special.**

### Before the method

One interceptor does these steps, for all methods, with what the schema says:

| Step                                                                  | Decided in                                                 |
| --------------------------------------------------------------------- | ---------------------------------------------------------- |
| 1. Find who calls, and check the lowest role. Before the body is read | [ADR-0012](0012-users-and-rights.md#who-can-call-a-method) |
| 2. Bring all names into one form, and find unknown ones               | [ADR-0013](0013-api.md#rules-for-agents)                   |
| 3. Take out the fields that are output only                           | [ADR-0013](0013-api.md#rules-in-the-schema)                |
| 4. Compare each path with the pattern of its resource                 | [ADR-0013](0013-api.md#paths-in-the-schema)                |
| 5. Run the rules of the schema                                        | [ADR-0013](0013-api.md#rules-in-the-schema)                |
| 6. Turn `me` and `current` into what they stand for                   | [ADR-0013](0013-api.md)                                    |
| 7. For `by_owner`: check whose it is                                  | [ADR-0012](0012-users-and-rights.md#who-can-call-a-method) |

- The mistakes of steps 2, 4 and 5 are in one error.
- **So a method never checks a role, a name, the form of a path or a rule of the schema again.** It can take a required field
  with `expect`.
- A test compares the list of requests in the code with the schema, so that no method is left out.

### The method

Each has the same parts, in this order. Most need only some of them:

1. Take the request as the generated type.
2. Read what is needed, and check what only the library knows: that it exists, the `etag`, and if something would go with it.
3. Change the files, if the truth is in files.
4. `db.write`: change the tables, and note each change for the `Activity`.
5. Wake the work that must follow ([ADR-0028](0028-background-work.md)).
6. Answer with the resource as Get gives it, read again with the same function.

### The module of a resource

Each has the same functions with the same names, if it needs them:

| Function                                       | Does                                                         |
| ---------------------------------------------- | ------------------------------------------------------------ |
| `from_row(row)`                                | Makes the message. The only place that does                  |
| `get(conn, id)`                                | Reads one, or gives the error `NOT_FOUND`                    |
| `list(conn, query)`                            | Reads a page                                                 |
| `insert`, `update`, `delete` with a connection | Changes the tables of the resource. Other modules call these |

### What all share

In `server/`, with one way to do each thing. A module that needs something new here asks for it first:

- **Pages:** a page token has the place in the list, a hash of the filter and order, and the seed of `random`. With another
  filter or order it is `INVALID_PAGE_TOKEN`. If the list changes between two pages, an item can be missed or come twice.
  Nobody reads long lists for so long that this matters.
- **Filters and order:** a list names its fields, functions and their SQL in one table. The same table makes the error for
  what is not supported, and is compared with the comment in the schema.
- **Update masks:** one function gives the fields to write, also if there is no mask.
- **Errors:** one function for each `ErrorReason`. It asks for the values that its message needs. No other code makes an
  error for a client.
- **IDs, times, `etag`** and the writing of files each have one function or type.

### The model to copy

- `library.rs`, `song.rs` and `playlist.rs` are the models: one with slow work, one with a large filter, and one that writes
  files. A new module looks like the nearest of them.
- If a better way is found, all modules change in one commit, and this ADR too.

## Alternatives considered

### The checks at the start of each method

- Easy to see. But 84 methods must not forget them, and a macro of the library runs only the rules, so a caller would get the
  mistakes in several rounds.

### A general function for all Get, List, Create and Delete methods

- Less code. But each resource gets its data in another way, and a general function has a switch for each of them. Functions
  with the same names are as easy to read, and can differ.

### A page token with the last item, and not its place

- Nothing is missed when a list changes. But each order needs its own comparison in SQL, also with fields that are not set.

## Consequences

- The schema decides how a call is checked. A wrong annotation is a wrong server.
- JSON is read two times. That costs less than 1 ms ([research](../research/connectrpc.md#one-step-before-all-methods)).
