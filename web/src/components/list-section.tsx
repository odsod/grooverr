import type { ReactNode } from "react";

type ListSectionProps = {
  /** Without a name there is no heading. */
  name: string;
  /** At the right of the heading. */
  note?: string;
  children: ReactNode;
};

/** A part of a list below its heading, which stays at the top while the rows scroll by. */
export function ListSection({ name, note, children }: ListSectionProps) {
  return (
    <section aria-label={name || "Songs"}>
      {name && (
        <h2 className="sticky top-0 z-10 flex h-9 items-center justify-between gap-3 border-b bg-secondary px-3 font-display text-base text-secondary-foreground">
          <span className="truncate">{name}</span>
          {note !== undefined && (
            <span className="font-sans text-xs whitespace-nowrap text-muted-foreground tabular-nums">{note}</span>
          )}
        </h2>
      )}
      <ul>{children}</ul>
    </section>
  );
}
