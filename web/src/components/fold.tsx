import { ChevronRightIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

type FoldProps = {
  name: string;
  /** At the right, such as how many there are. */
  note: string;
  isOpen: boolean;
  /** Not set if it is always open, as in a search. */
  onToggle: (() => void) | undefined;
  children: ReactNode;
};

/** A part of a list that folds. Its name stays at the top while the rows scroll by. */
export function Fold({ children, ...heading }: FoldProps) {
  return (
    <section aria-label={heading.name}>
      <div className="sticky top-0 z-20">
        <FoldHeading {...heading} />
      </div>
      {heading.isOpen && <ul>{children}</ul>}
    </section>
  );
}

/** The same in a table. Its rows are parts of the same table, so that they have its headings. */
export function TableFold({ children, ...heading }: FoldProps) {
  return (
    <>
      <tbody className="sticky top-0 z-20 block">
        <tr className="block">
          <th scope="rowgroup" className="block p-0 text-left font-normal">
            <FoldHeading {...heading} />
          </th>
        </tr>
      </tbody>
      {heading.isOpen && children}
    </>
  );
}

function FoldHeading({ name, note, isOpen, onToggle }: Omit<FoldProps, "children">) {
  return (
    <h2>
      <button
        type="button"
        aria-expanded={isOpen}
        disabled={!onToggle}
        onClick={onToggle}
        className="group flex h-9 w-full cursor-pointer items-center gap-2 border-b bg-secondary px-3 text-left font-display text-secondary-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset disabled:cursor-default"
      >
        <ChevronRightIcon className="size-4 transition-transform group-aria-expanded:rotate-90" />
        <span className="min-w-0 flex-1 truncate text-base">{name}</span>
        <span className="text-muted-foreground tabular-nums">{note}</span>
      </button>
    </h2>
  );
}

/** The parts that this browser keeps closed. */
export function useClosed(key: string) {
  const [closed, setClosed] = useState(() => read(key));
  const close = (names: string[]) => {
    localStorage.setItem(key, JSON.stringify(names));
    setClosed(names);
  };
  const toggle = (name: string) =>
    close(closed.includes(name) ? closed.filter((each) => each !== name) : [...closed, name]);
  return { closed, close, toggle };
}

function read(key: string): string[] {
  const saved: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
  return Array.isArray(saved) ? saved.filter((name) => typeof name === "string") : [];
}
