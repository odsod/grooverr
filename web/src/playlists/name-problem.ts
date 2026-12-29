import { fieldErrors, reasonOf } from "@/api/errors";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";

/** What is wrong with the name that a person gave to a playlist or a course, or nothing if the name is not the reason. */
export function nameProblem(error: unknown, what: "playlist" | "course" = "playlist"): string | undefined {
  if (reasonOf(error) === ErrorReason.ALREADY_EXISTS)
    return `There is a ${what} with this name already. Choose another name.`;
  const fields = fieldErrors(error);
  return fields[`${what}.display_name`] ?? fields.display_name;
}
