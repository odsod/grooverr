import type { UseMutationResult } from "@tanstack/react-query";
import { useState } from "react";

type Whole<List> = {
  /** As it shows now. */
  list: List;
  etag: string | undefined;
  /** Writes all of it, and shows it at once. */
  write: UseMutationResult<{ etag: string }, Error, List>;
};

/** Changes a list that is written as a whole, and takes back the last change. */
export function useUndo<List>({ list, etag, write }: Whole<List>) {
  const [last, setLast] = useState<{ what: string; before: List }>();
  /** `what` says it to the person, such as "Moved Neon Harbor". */
  const change = (next: List, what: string) => {
    // This also draws the page with the new list, before the next press.
    setLast({ what, before: list });
    write.mutate(next);
  };
  const onUndo = () => {
    if (last) write.mutate(last.before);
    setLast(undefined);
  };
  // Only while the list is as the last change left it. Else it would also take back what somebody else did.
  const canUndo = write.isPending || (write.isSuccess && write.data.etag === etag);
  return { change, undo: last && canUndo ? { what: last.what, onUndo } : undefined };
}
