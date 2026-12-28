# Resource types

Most APIs expose _resources_ (their primary nouns) which users are able to
create, retrieve, and manipulate. APIs are allowed to name their resource types
as they see fit, and are only required to ensure uniqueness within that API.
This means that it is possible (and often desirable) for different APIs to use
the same type name. For example, a Memcache and Redis API would both want to
use `instance` as a type name.

When mapping the relationships between APIs and their resources, however, it
becomes important to have a single, globally-unique type name. Additionally,
tools such as Kubernetes or GraphQL interact with APIs from multiple providers.

## Guidance

APIs **must** define a resource type for each resource in the API, according to
the following pattern: `{API Name}/{Type Name}`. Also see
API Name.

### Type name

The type name is an identifier that **must** be unique within the API, as
indicated by it's namespacing within the API name.

The type name:

- **must** only contain ASCII alphanumeric characters and dashes (`-`).
- **must** start with a lowercase letter.
- **must** be of the singular form of the resource.
- **must** use kebab case.
- **must** use all lowercase characters.

### Examples

Examples of API names and resource types include:

- `networking.istio.io/instance`
- `pubsub.example.com/topic`
- `pubsub.example.com/subscription`
- `spanner.example.com/database`
- `spanner.example.com/instance`
- `apis.example.com/user/user-event`

### Annotating resource types

APIs **must** annotate the resource types for each resource in the API

For protobuf, use the `aep.api.resource` annotation:

```proto
// A representation of a user event.
message UserEvent {
  option (aep.api.resource) = {
    type: "user.example.com/user-event"
    singular: "user-event"
    plural: "user-events"
    // define one or more patterns, e.g. if a resource has more than one parent.
    pattern: "projects/{project_id}/user-events/{user_event_id}"
    pattern: "folder/{folder_id}/user-events/{user_event_id}"
    pattern: "users/{user_id}/events/{user_event_id}"
  };

  // Name and other fields...
```

- The `type` field **must** be the resource type `{API Name}/{Type Name}`
- The `singular` field **must** be the kebab-case singular type name.
- The `plural` field **must** be the kebab-case plural of the singular.
- The `parent` field **must** be a list of all type names of parents of the
  resource.
  - If the resource has no parents, this field may be omitted.

The `pattern` field **must** match the `pattern` rule in the following grammar,
expressed as EBNF:

```ebnf
pattern = element, { "/", element };
element = variable | literal;
variable = "{", literal, "}";
```

Where `literal` matches the regex `a-z?`.

- Patterns **must** match the possible paths of the resource.
- Pattern variables (the segments within braces) **must** match the singular of
  the resource whose id is being matched by that value, suffixed with `_id`.
- Pattern variables (the segments within braces) **must** use snake case.

#### Pattern uniqueness

If multiple patterns are defined within a resource, the patterns defined **must
not** overlap in the set of resource paths that they can match. In other words,
a resource path may match at most one of the patterns.

For example, the following two patterns would not be valid for the same
resource:

- `user/{user}`
- `user/{user_part_1}~{user_part_2}`
