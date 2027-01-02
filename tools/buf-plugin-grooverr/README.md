# buf-plugin-grooverr

The conventions of our API as rules for `buf lint`. Why: [ADR-0023](../../docs/adr/0023-protobuf-schema.md#checks).

- `mise run check` runs the rules and their tests.
- To see all rules, also those of buf and AEP: `buf config ls-lint-rules --configured-only`.
- There are no exceptions. If a rule does not fit, correct the rule or the schema. `buf.yaml` does not allow
  `buf:lint:ignore`, and has the exceptions to the rules of AEP, with the reason.

## Add a rule

1. Write the convention in [ADR-0013](../../docs/adr/0013-api.md) or [ADR-0022](../../docs/adr/0022-api-schema.md).
2. Add the function, its line in `main.go`, and a good and a bad example in `rules_test.go`. A test fails for a rule
   without examples.
3. Add it to the table here.

The message says what to do, with the names from the schema.

## Conventions and their rules

Without a name before it, a rule is ours and has `GROOVERR_` before its name.

### Resources

| Convention                                                                               | Checked by                                             |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| A resource has a `path`, a type and a pattern                                            | AEP 4, 122                                             |
| A resource has one pattern                                                               | `ONE_PATTERN`                                          |
| A `parent` is always required                                                            | AEP 132, 133                                           |
| A resource with a parent has a field with the path of it                                 | `PARENT_FIELD`                                         |
| Standard fields come first, in one order                                                 | `STANDARD_FIELDS`                                      |
| Standard fields where one fits, such as `display_name`                                   | Partly AEP 122, 142, 148. If one fits is a judgment    |
| Links go one way, in the order of ADR-0022                                               | `RESOURCE_ORDER`                                       |
| A link has the name of its resource at the end, or `resource` if it can be of many types | `LINK_NAME`                                            |
| A text with the name of a resource, and `unreachable`, has a `resource_reference`        | `LINK_NAME`                                            |
| So has a text whose comment shows a path of ours, such as `packs/my-pack`                | `LINK_NAME`                                            |
| What stands for another resource has its `display_name`                                  | `LINK_DISPLAY_NAME`                                    |
| Other facts of another resource only if the list can filter or sort by them              | No: if a fact is a copy is a judgment                  |
| A name from a file that points to nothing is `unresolved_<field>`                        | `UNRESOLVED`                                           |
| What is wrong is `repeated Problem problems`                                             | `PROBLEMS`                                             |
| Slow work is a `state`, with the names of AEP-216                                        | AEP 216, and `PROBLEMS` for `FAILED`                   |
| Each field says who writes it                                                            | `FIELD_BEHAVIOR`                                       |
| Zero and "not set" are different                                                         | `EDITION`. What "not set" means is in the comment only |
| Input only is only for secrets                                                           | No: what is a secret is a judgment                     |
| A saved secret is never returned                                                         | No: it is what the server does                         |

### Files and names

| Convention                                                  | Checked by                                                            |
| ----------------------------------------------------------- | --------------------------------------------------------------------- |
| One type at the top of a file, with the name of the file    | `FILE_LAYOUT`                                                         |
| A type that only one message uses is nested in it           | `SHARED_TYPE`                                                         |
| A nested type is directly below the first field that has it | `NESTED_BELOW_USE`                                                    |
| A rule on several fields is directly below the last of them | `RULE_BELOW_FIELDS`                                                   |
| Enum values have no prefix, except where needed             | `ENUM_VALUE_PREFIX`                                                   |
| The value 0 is `UNSPECIFIED`                                | buf `ENUM_ZERO_VALUE_SUFFIX`, AEP 126                                 |
| ... and is never used                                       | `INPUT_RULES` for what comes in, except `view`. What goes out: server |
| An enum for each fixed set of values                        | No: if a set is fixed is a judgment                                   |
| Each service, method, field and value has a comment         | buf `COMMENTS`                                                        |
| A name is short and clear                                   | No: a judgment                                                        |

### Calls

| Convention                                                                                       | Checked by                                              |
| ------------------------------------------------------------------------------------------------ | ------------------------------------------------------- |
| Each resource has its own service, and each call names the resource                              | `FILE_LAYOUT`, AEP 136                                  |
| Standard methods have the standard shape                                                         | AEP 131 to 135                                          |
| Calls that only read say so, and an update can be sent again                                     | `IDEMPOTENCY`                                           |
| The mask of an update has all fields that can be written                                         | `UPDATE_REQUEST`                                        |
| An update of a resource with an `etag` needs it                                                  | `UPDATE_REQUEST`                                        |
| What can be created has a `create_time`                                                          | `CREATE_TIME`                                           |
| What can be updated has an `update_time`                                                         | `UPDATE_TIME`. If a file still knows a time: a judgment |
| A create says which fields must be there                                                         | `CREATE_REQUEST`                                        |
| Pages of at most 1000, `total_size`, what a `filter` supports, and a rule for `order_by`         | `LIST_CALL`, AEP 158                                    |
| What a list leaves out comes with a `view`, and never with a `read_mask`                         | `READ_MASK`                                             |
| A resource with a `view` says which one it has, and below it are the fields that only `FULL` has | `VIEW`                                                  |
| One field of each `oneof` must be set                                                            | `ONEOF_REQUIRED`                                        |
| A secret is not in debug output                                                                  | `REDACT`                                                |
| The comment of a filter has the same fields as the code                                          | No: a test of the server                                |
| A batch has a single method beside it, a limit, and one place for all                            | `BATCH_CALL`                                            |
| To delete needs `force` if other resources go too, but not for a singleton                       | `FORCE`                                                 |
| `REQUIRED` and the rule `required` go together                                                   | `REQUIRED`                                              |
| What we know about valid values is a rule                                                        | `INPUT_RULES`, `NUMBER_RULES`. Else a judgment          |
| Each number has a rule for its valid values, and is finite                                       | `NUMBER_RULES`. If the values are right: a judgment     |
| A path is in the pattern of what the field refers to                                             | No: the server, with the schema                         |
| A comment does not repeat the format of a path                                                   | A judgment                                              |
| Each method says who can call it, and its comment does not repeat it                             | `ACCESS`. If it is the right role: a judgment           |
| Errors say all that is wrong, and how to go on                                                   | No: what the server does                                |
| Unknown fields are errors, and both forms of a name work                                         | No: what the server does                                |
| IDs are readable, and made as in ADR-0022                                                        | No: what the server does                                |
| Inside `v1` nothing is removed or changed                                                        | `buf breaking`, when the project is stable              |
| Use what exists, and simple before complete                                                      | No: judgments                                           |
