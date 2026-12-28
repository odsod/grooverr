# Long-running operations

Occasionally, a service may need to expose an operation that takes a
significant amount of time to complete. In these situations, it is often a poor
user experience to simply block while the task runs; rather, it is better to
return some kind of promise to the user, and allow the user to check back in
later.

The long-running request pattern is roughly analogous to a Future in Python
or Java, or a Node.js Promise. Essentially, the user is given a token that
can be used to track progress and retrieve the result.

## Guidance

Operations that might take a significant amount of time to complete:

- **should** return an `Operation` resource that can be used to track the
  status of the request and ultimately retrieve the result.
- **must** match other AEP guidance that would apply to the method otherwise
  (such as status code)

**Note:** User expectations can vary on what is considered "a significant
amount of time" depending on what work is being done. A good rule of thumb is
10 seconds.

### Operation representation

The response to a long-running request **must** be an `Operation`.

Protocol buffer APIs **must** use the common component
`aep.api.Operation`.

### Querying an operation

The service **must** provide an endpoint to query the status of the operation,
which **must** accept the operation path and **should not** include other
parameters:

```http
GET /v1/operations/{operation} HTTP/2
Host: library.example.com
Accept: application/json
```

The endpoint **must** return a `Operation` as described above.

### Standard methods

APIs **may** return an `Operation` from the `Create`,
`Update`, or `Delete` standard methods if appropriate. In
this case, the `response` field **must** be the standard and expected response
type for that standard method.

When creating or deleting a resource with a long-running request, the resource
**should** be included in `List` and `Get` calls;
however, the resource **should** indicate that it is not usable, generally with
a state enum.

### Parallel requests

A resource **may** accept multiple requests that will work on it in parallel,
but is not obligated to do so:

- Resources that accept multiple parallel requests **may** place them in a
  queue rather than work on the requests simultaneously.
- A resource that does not permit multiple requests in parallel (denying any
  new request until the one that is in progress finishes) **must** return
  `ALREADY_EXISTS / 409` if a user attempts a parallel request, and include an
  error message explaining the situation.

### Expiration

APIs **may** allow their operation resources to expire after sufficient time
has elapsed after the request completed.

**Note:** A good rule of thumb for operation expiry is 30 days.

### Errors

Errors that prevent a long-running request from _starting_ **must** return an
error response, similar to any other method.

Errors that occur over the course of a request **may** be placed in the
metadata message. The errors themselves **must** still be represented with a
canonical error object.
