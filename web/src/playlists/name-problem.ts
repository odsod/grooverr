import { fieldErrors, reasonOf } from "@/api/errors";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";

/** What is wrong with the name that a person gave to a playlist, or nothing if the name is not the reason. */
export function nameProblem(error: unknown): string | undefined {
  if (reasonOf(error) === ErrorReason.ALREADY_EXISTS)
    return "There is a playlist with this name already. Choose another name.";
  const fields = fieldErrors(error);
  return fields["playlist.display_name"] ?? fields.display_name;
}
