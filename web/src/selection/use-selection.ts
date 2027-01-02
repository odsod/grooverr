import { useCallback, useState } from "react";

/** As many as one call of the API takes. */
const MOST = 1000;

type SelectionOptions = {
  /** The IDs of the rows that are loaded. */
  ids: string[];
  /** How many rows there are, also those that are not loaded. */
  total: number;
  /** Loads the other rows, and gives the IDs of all. Nothing if that fails. */
  loadAll?: () => Promise<string[] | undefined>;
};

export type Selection = {
  /** Not set while nobody selects. */
  chosen: ReadonlySet<string> | undefined;
  onSwitch: () => void;
  onSelect: (id: string) => void;
  isAll: boolean;
  onAll: () => void;
  /** Why not all can be selected at once. */
  whyNotAll: string | undefined;
};

/** Which rows of a table are selected. It ends with the table, such as with another filter. */
export function useSelection({ ids, total, loadAll }: SelectionOptions): Selection {
  const [chosen, setChosen] = useState<ReadonlySet<string>>();
  const [isLoading, setIsLoading] = useState(false);
  // The same at each render, because the rows of a long list are kept.
  const onSelect = useCallback(
    (id: string) =>
      setChosen((old) => {
        const next = new Set(old);
        if (!next.delete(id)) next.add(id);
        return next;
      }),
    [],
  );
  const isAll = chosen !== undefined && total > 0 && chosen.size >= total;
  const chooseAll = async () => {
    setIsLoading(true);
    const all = loadAll && ids.length < total ? await loadAll() : ids;
    setIsLoading(false);
    // It can have ended while the rest was loaded.
    if (all) setChosen((old) => old && new Set(all));
  };
  return {
    chosen,
    onSwitch: () => setChosen(chosen ? undefined : new Set()),
    onSelect,
    isAll,
    onAll: () => (isAll ? setChosen(new Set()) : void chooseAll()),
    whyNotAll: whyNotAll(total, isLoading),
  };
}

function whyNotAll(total: number, isLoading: boolean): string | undefined {
  if (total > MOST) return `Only ${MOST.toLocaleString("en")} can be selected at once. Use the filters to find fewer.`;
  return isLoading ? "Loading the others…" : undefined;
}
