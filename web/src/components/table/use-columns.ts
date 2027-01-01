import { type ColumnDef, type RowData, useTable } from "@tanstack/react-table";
import { useCallback, useMemo, useState } from "react";

import { type Features, features } from "@/components/table/features";
import { withoutRoom } from "@/components/table/fit";
import { toOrderBy, toSorting } from "@/components/table/order-by";

type ColumnsOptions<T extends RowData> = {
  /** Made outside of the component, or kept. Else each cell is made again at each render. */
  columns: ColumnDef<Features, T>[];
  rows: T[];
  getRowId: (row: T) => string;
  /** In rem, for the buttons at the end of each row. */
  actions: number;
  /** The `order_by` of the list. */
  orderBy?: string | undefined;
  /** Not set if the order cannot change. */
  onOrderBy?: ((orderBy: string) => void) | undefined;
};

export type TableLayout = {
  /** What changed, if the same table has other columns. */
  columns: string;
  /** There is no room for any column that can go. */
  isNarrow: boolean;
  actions: number;
};

/** A table with the columns that have room. `measure` is the `ref` of its `Table`. */
export function useColumns<T extends RowData>(options: ColumnsOptions<T>) {
  const { columns, rows, getRowId, actions, orderBy, onOrderBy } = options;
  const [room, setRoom] = useState(0);
  const measure = useCallback((element: HTMLElement | null) => {
    if (!element) return undefined;
    // Whole rem, so that a window that changes its size does not draw all rows at each pixel.
    const read = () => setRoom(Math.floor(element.clientWidth / remInPixels()));
    read();
    const observer = new ResizeObserver(read);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const sorting = useMemo(() => toSorting(orderBy), [orderBy]);
  const gone = useMemo(
    () =>
      withoutRoom(
        columns.map(({ id = "", enableHiding = true, meta }) => ({
          id,
          width: meta?.width ?? 0,
          stays: !enableHiding,
        })),
        { room, actions, sortedBy: sorting[0]?.id },
      ),
    [columns, room, actions, sorting],
  );
  const columnVisibility = useMemo(() => Object.fromEntries(gone.map((id) => [id, false])), [gone]);
  const table = useTable({
    features,
    columns,
    data: rows,
    getRowId,
    state: { columnVisibility, sorting },
    manualSorting: true,
    enableSorting: onOrderBy !== undefined,
    enableSortingRemoval: false,
    enableMultiSort: false,
    sortDescFirst: false,
    onSortingChange: (change) => onOrderBy?.(toOrderBy(typeof change === "function" ? change(sorting) : change)),
  });
  const shown = table.getVisibleLeafColumns();
  const ids = shown.map(({ id }) => id).join();
  const isNarrow = shown.every((column) => !column.getCanHide());
  const layout = useMemo((): TableLayout => ({ columns: ids, isNarrow, actions }), [ids, isNarrow, actions]);
  return { table, layout, measure };
}

function remInPixels(): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
}
