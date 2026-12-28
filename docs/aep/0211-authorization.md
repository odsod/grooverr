# Authorization checks

The majority of operations, whether reads or writes, require authorization:
permission to do the thing the user is asking to do. Additionally, it is
important to be careful how much information is provided to _unauthorized_
users, since leaking information can be a security concern.

## Guidance

Services **must** check authorization before validating any request, to ensure
both a secure API surface and a consistent user experience. An operation
**may** require multiple permissions or preconditions in order to grant
authorization.

If a request can not pass the authorization check for any reason, the service
**must** error with `403 Forbidden`, and the corresponding error message
**must** look like: "Permission `{p}` denied on resource `{r}` (or it might not
exist)." This avoids leaking resource existence.

If it is not possible to determine authorization for a resource because the
resource does not exist, the service **should** check authorization to read
children on the parent resource, and return `404 Not Found` if the
authorization check passes.

### Multiple operations

A service could encounter a situation where it has two different operations
with two different permissions, either of which would reveal the existence of a
resource if called, but a user only has permission to call one of them.

In this situation, the service **must** only check for authorization applicable
to the operation being called, rather than check for related authorization that
would provide permission to reveal existence. Such algorithms are complicated
to implement correctly and prone to accidental leaks.

For example, consider a scenario where:

- A resource exists within a given collection that a user is unable to read.
- The user _does_ have the ability to create other resources, and the
  collection uses user-specified IDs (meaning that a failure because of a
  duplicate ID would reveal existance).

In this situation, the get or create methods **must** still only check _their_
permissions when determining what error to return, and not one another's.
