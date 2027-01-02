import type { ReactNode } from "react";

import { Problems } from "@/components/problems";
import type { Found } from "@/settings/found";

type FoundLineProps = {
  found: Found;
  /** To choose it, before its name. */
  choice?: ReactNode;
  /** To add it, at the end. */
  action?: ReactNode;
};

/** One game or song folder that Grooverr found: enough to know if it is the right one. */
export function FoundLine({ found, choice, action }: FoundLineProps) {
  const { name, about, directory, isReadOnly, problems } = found;
  return (
    <div className="flex items-start gap-3 p-3">
      {choice}
      <div className="min-w-0 flex-1">
        <p className="font-medium wrap-anywhere">{name}</p>
        <p className="text-muted-foreground tabular-nums">
          {about}
          {isReadOnly && " · read-only"}
        </p>
        <p className="text-xs wrap-anywhere text-muted-foreground">{directory}</p>
        <Problems problems={problems} />
      </div>
      {action}
    </div>
  );
}
