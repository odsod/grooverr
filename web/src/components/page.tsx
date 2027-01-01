import { ChevronRightIcon } from "lucide-react";
import type { ReactNode, Ref } from "react";

type PageProps = {
  /** The link to the page above this one. */
  from?: ReactNode;
  title: ReactNode;
  /** Beside the title, such as how many there are. */
  note?: ReactNode;
  /** Search, views and actions. */
  tools?: ReactNode;
  /** The panel of what is open. At the side on a computer, and below the list on a phone. */
  details?: ReactNode;
  children: ReactNode;
};

/** The frame of each page: a title with its tools, the list, and the details of what is open. */
export function Page({ from, title, note, tools, details, children }: PageProps) {
  return (
    <main className="flex min-h-0 flex-1 flex-col gap-3 p-3 md:p-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <h1 className="flex min-w-0 items-center gap-2 font-title text-lg">
          {from && (
            <>
              <span className="shrink-0 text-muted-foreground hover:text-foreground">{from}</span>
              <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
            </>
          )}
          <span className="truncate">{title}</span>
        </h1>
        {note !== undefined && <output className="text-muted-foreground tabular-nums">{note}</output>}
        {tools}
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-4 md:flex-row">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-3">{children}</div>
        {details && <aside className="max-h-[45dvh] shrink-0 overflow-y-auto md:max-h-none md:w-80">{details}</aside>}
      </div>
    </main>
  );
}

/** The box around a list. Only the list scrolls, so the title and the tools stay. */
export function ListBox({ ref, children }: { ref?: Ref<HTMLDivElement>; children: ReactNode }) {
  return (
    <div
      ref={ref}
      className="min-h-0 flex-1 overflow-y-auto overscroll-contain rounded-lg border bg-card text-card-foreground"
    >
      {children}
    </div>
  );
}

export function Loading() {
  // Some places have no height of their own.
  return <div className="min-h-14 flex-1 animate-pulse rounded-lg bg-muted" />;
}
