import { Code, ConnectError } from "@connectrpc/connect";

import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";
import { BadRequestSchema, ErrorInfoSchema } from "@/gen/errors/google/rpc/error_details_pb";

/** Why a call failed, or nothing if the answer is not one of Grooverr. */
export function reasonOf(error: unknown): ErrorReason | undefined {
  const [info] = ConnectError.from(error).findDetails(ErrorInfoSchema);
  return info && isReason(info.reason) ? ErrorReason[info.reason] : undefined;
}

function isReason(name: string): name is keyof typeof ErrorReason {
  return name in ErrorReason;
}

/** What is wrong with each field of the request, by its name in the schema, such as `user.password`. */
export function fieldErrors(error: unknown): Record<string, string> {
  const details = ConnectError.from(error).findDetails(BadRequestSchema);
  const violations = details.flatMap((detail) => detail.fieldViolations);
  return Object.fromEntries(violations.map(({ field, description }) => [field, description]));
}

/** If the server did not answer, so that the same call can work soon. */
export function isUnreachable(error: unknown): boolean {
  const { code } = ConnectError.from(error);
  // `fetch` fails without a code. A proxy in front of a server that is down answers with 502 to 504.
  return code === Code.Unavailable || (code === Code.Unknown && reasonOf(error) === undefined);
}

/** An error for a person. The text of the API says what is wrong and what to do, so most reasons need no text of ours. */
export function describeError(error: unknown): { title: string; detail: string } {
  if (isUnreachable(error)) {
    return {
      title: "Grooverr does not answer",
      detail: "Check that the server runs, and that you are on its network.",
    };
  }
  const detail = ConnectError.from(error).rawMessage;
  switch (reasonOf(error)) {
    case ErrorReason.WRONG_PASSWORD:
      return { title: "The name or the password is wrong", detail: "Nothing else is wrong. Try it again." };
    case ErrorReason.ROLE_TOO_LOW:
      return { title: "Your role is not enough for this", detail };
    case ErrorReason.NOT_FOUND:
      return { title: "It is not there any more", detail };
    case ErrorReason.ETAG_MISMATCH:
      return { title: "Somebody else changed it first", detail };
    case ErrorReason.BLOCKED_BY_PROBLEM:
      return { title: "A problem must be corrected first", detail };
    default:
      return { title: "That did not work", detail };
  }
}
