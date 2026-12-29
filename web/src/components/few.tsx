import type { ReactNode } from "react";

/** How many show before "View all". */
export const FEW = 8;

type FewProps = {
  name: string;
  /** Such as who says so. */
  note?: string | undefined;
  total: number;
  onAll: () => void;
  children: ReactNode;
};

/** The first few of a longer list. Not there if the list is empty. */
export function Few({ name, note, total, onAll, children }: FewProps) {
  if (total === 0) return null;
  return (
    <section aria-label={name}>
      <h2 className="sticky top-0 z-20 flex h-9 items-center justify-between border-b bg-secondary px-3 font-display text-secondary-foreground">
        <span className="min-w-0 truncate text-base">
          {name} {note && <span className="ml-2 text-sm text-muted-foreground">{note}</span>}
        </span>
        {total > FEW && (
          <button
            type="button"
            onClick={onAll}
            className="shrink-0 cursor-pointer text-primary tabular-nums outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
          >
            View all {total.toLocaleString("en")}
          </button>
        )}
      </h2>
      {children}
    </section>
  );
}
