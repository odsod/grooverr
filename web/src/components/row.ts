/** A line of a list that opens something. */
export const ROW =
  "wheel relative flex min-h-14 items-center gap-3 border-b px-3 py-1.5 hover:bg-muted has-[>div>button[aria-current=true]]:bg-accent";

/** The whole row takes the press, but what is above it (`relative`), such as "Get". */
export const OPEN =
  "min-w-0 cursor-pointer text-left outline-none after:absolute after:inset-0 after:rounded-[inherit] focus-visible:after:outline-2 focus-visible:after:-outline-offset-2 focus-visible:after:outline-ring";
