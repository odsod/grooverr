import { createContext } from "react";

/** Where the bar of a selection goes: below the list, which scrolls. A page without it has no selection. */
export const BarPlace = createContext<HTMLElement | null>(null);
