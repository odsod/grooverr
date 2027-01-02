import { type ColumnDef, type RowData, useTable } from "@tanstack/react-table";
import { useCallback, useMemo, useState } from "react";

import { type Choice, NO_CHOICE, orderOf, readChoice, withOrder, withShown } from "@/components/table/choice";
import type { ColumnMenuProps } from "@/components/table/column-menu";
import { type Features, features } from "@/components/table/features";
import { fit } from "@/components/table/fit";
import { toOrderBy, toSorting } from "@/components/table/order-by";
import type { Selection } from "@/selection/use-selection";

/** In rem, for the button of the menu, if the rows have no buttons at their end. */
const MENU = 1.75;
/** In rem, for the button beside it that lets a person select rows. */
const SELECT = 2;
/** In rem, for the box at the start of each row and the gap after it. */
const BOX = 2;

type ColumnsOptions<T extends RowData> = {
  /** Which rows these are, such as `packs`. Each kind has one choice of columns, in all places that show it. */
  kind: string;
  /** All that the kind has. Made outside of the component, because else each cell is made again at each render. */
  columns: ColumnDef<Features, T>[];
  /** The IDs of those that this place does not have, such as numbers of a site that is off. */
  missing?: string[];
  rows: T[];
  getRowId: (row: T) => string;
  /** In rem, for the buttons at the end of each row. */
  actions: number;
  /** Which rows are selected. Not set if this table cannot select. */
  selection?: Selection | undefined;
  /** The `order_by` of the list. */
  orderBy?: string | undefined;
  /** Not set if the headings do not sort. */
  onOrderBy?: ((orderBy: string) => void) | undefined;
};

export type TableLayout = {
  /** What shows, in its order. A row that is kept draws again if it changes. */
  columns: string;
  /** What is on, but has no room. */
  withoutRoom: string[];
  /** There is no room for any column that can go. */
  isNarrow: boolean;
  /** In rem, at the end of each row. */
  actions: number;
};

/** A table with the columns that a person wants and that have room. `measure` is the `ref` of its `Table`. */
export function useColumns<T extends RowData>(options: ColumnsOptions<T>) {
  const { kind, columns, missing = [], rows, getRowId, selection, orderBy, onOrderBy } = options;
  const { room: whole, measure } = useRoom();
  const room = selection?.chosen ? whole - BOX : whole;
  const buttons = selection ? MENU + SELECT : MENU;
  const { choice, setChoice } = useChoice(kind);
  const sorting = useMemo(() => toSorting(orderBy), [orderBy]);
  const sortedBy = sorting[0]?.id;

  const without = missing.join();
  const { order, lines, isNarrow, actions, withoutRoom, columnVisibility } = useMemo(() => {
    const gone = without.split(",");
    const all = columns
      .map(({ id = "", header, enableHiding = true, meta }) => ({
        id,
        name: typeof header === "string" ? header : id,
        width: meta?.width ?? 0,
        stays: !enableHiding,
        isOnAtFirst: !meta?.isExtra,
      }))
      .filter(({ id }) => !gone.includes(id));
    const places = orderOf(movableOf(columns), choice);
    const optional = all.filter(({ stays }) => !stays).toSorted((a, b) => places.indexOf(a.id) - places.indexOf(b.id));
    const isOn = ({ id, isOnAtFirst }: { id: string; isOnAtFirst: boolean }) =>
      id === sortedBy || (choice.shown[id] ?? isOnAtFirst);
    const wanted = [...all.filter(({ stays }) => stays), ...optional.filter(isOn)];
    const narrow = fit(wanted, { room, actions: options.actions, sortedBy });
    // On a phone, the buttons of the heading are above what is there, and take no room.
    const end = narrow.isNarrow ? options.actions : Math.max(options.actions, buttons);
    const found = narrow.isNarrow ? narrow : fit(wanted, { room, actions: end, sortedBy });
    const shown = new Set(wanted.map(({ id }) => id).filter((id) => !found.withoutRoom.includes(id)));
    return {
      order: [...all.filter(({ stays }) => stays), ...optional].map(({ id }) => id),
      lines: optional.map((column) => ({
        ...column,
        isShown: isOn(column),
        isSorted: column.id === sortedBy,
        isWithoutRoom: found.withoutRoom.includes(column.id),
      })),
      isNarrow: found.isNarrow,
      actions: end,
      withoutRoom: found.withoutRoom,
      columnVisibility: Object.fromEntries(columns.map(({ id = "" }) => [id, shown.has(id)])),
    };
  }, [columns, without, choice, room, buttons, options.actions, sortedBy]);

  const table = useTable({
    features,
    columns,
    data: rows,
    getRowId,
    state: { columnVisibility, columnOrder: order, sorting },
    manualSorting: true,
    enableSorting: onOrderBy !== undefined,
    enableSortingRemoval: false,
    enableMultiSort: false,
    sortDescFirst: false,
    onSortingChange: (change) => onOrderBy?.(toOrderBy(typeof change === "function" ? change(sorting) : change)),
  });
  const shownNow = order.filter((id) => columnVisibility[id]).join();
  const layout = useMemo(
    (): TableLayout => ({ columns: shownNow, withoutRoom, isNarrow, actions }),
    [shownNow, withoutRoom, isNarrow, actions],
  );
  const menu: ColumnMenuProps = {
    columns: lines,
    onShow: (id, isOn) => {
      const line = lines.find((each) => each.id === id);
      if (line) setChoice(withShown(choice, id, isOn, line.isOnAtFirst));
    },
    onMove: (ids) => setChoice(withOrder(movableOf(columns), choice, ids)),
    onSetBack: choice.order.length + Object.keys(choice.shown).length > 0 ? () => setChoice(NO_CHOICE) : undefined,
  };
  return { table, layout, menu, measure };
}

/** In the order that they have at first. */
function movableOf<T extends RowData>(columns: ColumnDef<Features, T>[]): string[] {
  return columns.filter(({ enableHiding = true }) => enableHiding).map(({ id = "" }) => id);
}

/** What this browser keeps for a kind of row. */
function useChoice(kind: string) {
  const key = `columns.${kind}`;
  const [choice, setChoice] = useState(() => readChoice(localStorage.getItem(key)));
  const change = (next: Choice) => {
    localStorage.setItem(key, JSON.stringify(next));
    setChoice(next);
  };
  return { choice, setChoice: change };
}

/** How wide the table is, in rem. */
function useRoom() {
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
  return { room, measure };
}

function remInPixels(): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
}
