---
date: 2026-12-28
sources:
  - https://buf.build/docs/bsr/checks/plugins/
  - https://github.com/bufbuild/bufplugin-go
---

# buf check plugins

Studied 2026-12-28, with `buf` 1.76.0 and `bufplugin-go` 0.11.1. A check plugin adds lint rules to `buf lint`, or
rules for breaking changes to `buf breaking`.

- **It is a program** that gets the compiled schema and answers with a list of mistakes. `buf` starts it once for
  each run ([overview](https://buf.build/docs/bsr/checks/plugins/)).
- **Only Go has a library,** [`bufplugin-go`](https://github.com/bufbuild/bufplugin-go). The rules of buf itself use
  it. The protocol is open for other languages, but nothing is documented for them.
- The library is not yet 1.0, and its makers say that it can change.

## What a rule can do

- It sees files, messages, fields, enums and methods, with options, comments and lines.
- `// buf:lint:ignore <RULE>`, `use`, `except` and `ignore_only` work as for the rules of buf.
- Rules can be in a category, so that `buf.yaml` names only the category.
- Our options, such as those of AEP and protovalidate, need their generated Go packages. An extension without one is
  still there, as an unknown field.

## How `buf` finds the plugin

| In `buf.yaml`                                    | Time of `buf lint` | Notes                                     |
| ------------------------------------------------ | ------------------ | ----------------------------------------- |
| No plugin of ours                                | 0.3 s              | With the plugin of AEP                    |
| A list with a command: `["go", ..., "run", "."]` | 1.0 s              | Nothing to install. 7 s with empty caches |
| A WebAssembly file                               | 1.6 s              | 20 MB, and one more build step            |
| A name on `PATH`                                 | Not measured       | Each person must install it               |
| A plugin on the server of buf                    | Not tried          | Needs an account to publish               |

- The documents name only the last three. A list with a command works too.
- Measured with five rules on 45 files, on one laptop.

## Tests

- `checktest` in the library compiles `.proto` files from folders. All imports must be in them.
- The schema can also be compiled in memory with [`protocompile`](https://github.com/bufbuild/protocompile), and the
  imports taken from the generated Go packages. So a test can have its example beside it.
