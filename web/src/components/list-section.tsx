import { cn } from "cn";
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
        <div className={STAYS}>
          <SectionHeading name={name} note={note} />
        </div>
      )}
      <ul>{children}</ul>
    </section>
  );
}

/** The same in a table. */
export function TableSection({ name, note, children }: ListSectionProps) {
  return (
    <tbody aria-label={name || "Songs"} className="block">
      {name && (
        <tr className={cn("block", STAYS)}>
          <th scope="rowgroup" className="block p-0 text-left font-normal">
            <SectionHeading name={name} note={note} />
          </th>
        </tr>
      )}
      {children}
    </tbody>
  );
}

const STAYS = "sticky top-0 z-10";

/** The heading by itself, such as above the names of the columns. */
export function SectionHeading({ name, note }: { name: string; note?: string | undefined }) {
  return (
    <h2 className="flex h-9 items-center justify-between gap-3 border-b bg-secondary px-3 font-display text-base text-secondary-foreground">
      <span className="truncate">{name}</span>
      {note !== undefined && (
        <span className="font-sans text-xs whitespace-nowrap text-muted-foreground tabular-nums">{note}</span>
      )}
    </h2>
  );
}
