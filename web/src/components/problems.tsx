import type { Problem } from "@/gen/api/grooverr/v1/problem_pb";

/** What is wrong with something, in the words of the API. */
export function Problems({ problems }: { problems: Problem[] }) {
  return problems.map(({ message }) => (
    <p key={message} role="alert" className="wrap-anywhere text-destructive">
      {message}
    </p>
  ));
}
