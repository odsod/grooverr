import { useState } from "react";

/**
 * The error of a change, until the same thing is changed without one. A mutation itself forgets it at the next press, also if
 * that one is about something else.
 */
export function useKeptError() {
  const [kept, setKept] = useState<{ of: string; error: Error }>();
  return {
    error: kept?.error ?? null,
    onFailed: (of: string, error: Error) => setKept({ of, error }),
    onWorked: (of: string) => setKept((now) => (now?.of === of ? undefined : now)),
  };
}
