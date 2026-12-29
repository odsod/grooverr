import type { ReactNode } from "react";

type PageProps = {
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
export function Page({ title, note, tools, details, children }: PageProps) {
  return (
    <main className="flex min-h-0 flex-1 flex-col gap-3 p-3 md:p-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <h1 className="font-title text-lg">{title}</h1>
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
export function ListBox({ children }: { children: ReactNode }) {
  return (
    <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain rounded-lg border bg-card text-card-foreground">
      {children}
    </div>
  );
}

export function Loading() {
  return <div className="flex-1 animate-pulse rounded-lg bg-muted" />;
}
