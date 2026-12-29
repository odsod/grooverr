import type { ReactNode } from "react";

type ListSectionProps = {
  /** Without a name there is no heading. */
  name: string;
  children: ReactNode;
};

/** A part of a list below its heading, which stays at the top while the rows scroll by. */
export function ListSection({ name, children }: ListSectionProps) {
  return (
    <section aria-label={name || "Songs"}>
      {name && (
        <h2 className="sticky top-0 z-10 flex h-9 items-center border-b bg-secondary px-3 font-display text-base text-secondary-foreground">
          {name}
        </h2>
      )}
      <ul>{children}</ul>
    </section>
  );
}
