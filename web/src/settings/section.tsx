import type { ReactNode } from "react";

/** The box around the lines or the form of a section. */
export const BOX = "rounded-lg border bg-card text-card-foreground";

/** One subject on a page of settings. */
export function Section({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="grid grid-cols-1 gap-2">
      <h2 className="font-display text-base">{title}</h2>
      {note !== undefined && <p className="text-muted-foreground">{note}</p>}
      {children}
    </section>
  );
}
