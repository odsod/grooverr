import { FlexRender, type ReactTable, type Row, type RowData } from "@tanstack/react-table";
import { cn } from "cn";
import { ChevronRightIcon } from "lucide-react";
import type { ComponentProps, CSSProperties, ReactNode, Ref } from "react";

import { OPEN } from "@/components/row";
import { ColumnMenu, type ColumnMenuProps } from "@/components/table/column-menu";
import type { Features } from "@/components/table/features";
import type { TableLayout } from "@/components/table/use-columns";

/**
 * Around the heading and the rows. The `ref` of the first one is `measure` of `useColumns`. Its parts are blocks, and the rows
 * lay out their cells, so that rows can stick, open, and be drawn only where they show.
 */
export function Table({ className, ...props }: ComponentProps<"table">) {
  return <table className={cn("@container block", className)} {...props} />;
}

type Width = { width: number; align?: "right"; isName?: true };

/** The place of a column, the same in the heading and in each row. */
function placeOf(meta: Width | undefined): { className: string; style?: CSSProperties } {
  if (meta?.isName) return { className: "min-w-0 flex-1 p-0" };
  return {
    className: cn("shrink-0 p-0", meta?.align === "right" && "text-right tabular-nums"),
    style: { width: `${meta?.width ?? 0}rem` },
  };
}

type TableHeadingProps<T extends RowData> = {
  table: ReactTable<Features, T>;
  layout: TableLayout;
  menu: ColumnMenuProps;
  /** The rows open below themselves, and have a sign for it. */
  expands?: boolean;
  className?: string;
};

/** The names of the columns. A press sorts by one, and one more turns the order around. */
export function TableHeading<T extends RowData>({ table, layout, menu, expands, className }: TableHeadingProps<T>) {
  const headers = table.getFlatHeaders();
  return (
    <thead className={cn("block", className)}>
      <tr
        // In place of the sign and the buttons of the rows.
        className={cn(
          "relative flex h-8 items-center gap-3 border-b px-3 text-xs text-muted-foreground",
          expands && "pl-10",
        )}
        style={layout.actions > 0 ? { paddingRight: `${layout.actions + 1.5}rem` } : undefined}
      >
        {headers.map((header) => {
          const { column } = header;
          const { meta } = column.columnDef;
          const sorted = column.getIsSorted();
          const { className: place, style } = placeOf(meta);
          return (
            <th
              key={header.id}
              aria-sort={sorted ? (sorted === "asc" ? "ascending" : "descending") : undefined}
              title={meta?.title}
              style={style}
              className={cn(
                place,
                "flex items-center gap-1 font-normal whitespace-nowrap",
                meta?.align === "right" && "justify-end",
              )}
            >
              {column.getCanSort() ? (
                <button
                  type="button"
                  onClick={column.getToggleSortingHandler()}
                  className={cn(
                    "cursor-pointer outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring",
                    sorted && "text-foreground",
                  )}
                >
                  <FlexRender header={header} /> {sorted === "asc" && "↑"}
                  {sorted === "desc" && "↓"}
                </button>
              ) : (
                <FlexRender header={header} />
              )}
              {meta?.hint}
            </th>
          );
        })}
        <th className="absolute right-2 p-0 font-normal">
          <ColumnMenu {...menu} />
        </th>
      </tr>
    </thead>
  );
}

type TableRowProps<T extends RowData> = {
  row: Row<Features, T>;
  layout: TableLayout;
  isOpen: boolean;
  /** A press anywhere on the row. Not set if there is nothing to open. */
  onPress: (() => void) | undefined;
  /** It opens below itself, and not in a panel. */
  expands?: boolean;
  /** Nothing wraps: the name and the line below it are cut, so that the rows are as high as each other. */
  isFixed?: boolean;
  /** The buttons at the end. */
  actions?: ReactNode;
  className?: string;
  style?: CSSProperties;
  ref?: Ref<HTMLTableRowElement>;
};

/** One row, with its cells in line with the heading. */
export function TableRow<T extends RowData>(props: TableRowProps<T>) {
  const { row, layout, isOpen, onPress, expands = false, isFixed = false, actions, className, style, ref } = props;
  const words = wordsOf(row, layout.withoutRoom);
  return (
    <tr
      ref={ref}
      style={style}
      aria-current={expands ? undefined : isOpen}
      className={cn(
        "wheel relative flex min-h-12 items-center gap-3 border-b px-3",
        !isFixed && "py-1.5",
        // On a phone, the buttons go below a name that needs the room.
        !isFixed && layout.isNarrow && "flex-wrap gap-2",
        isOpen && !expands && "bg-accent text-accent-foreground shadow-glow outline-2 -outline-offset-2 outline-ring",
        !isOpen && "hover:bg-muted",
        className,
      )}
    >
      {expands && (
        <td className="shrink-0 p-0">
          <ChevronRightIcon className={cn("size-4 transition-transform", isOpen && "rotate-90")} />
        </td>
      )}
      {row.getVisibleCells().map((cell) => {
        const { meta } = cell.column.columnDef;
        const place = placeOf(meta);
        if (!meta?.isName)
          return (
            <td key={cell.id} {...place}>
              <FlexRender cell={cell} />
            </td>
          );
        const below = meta.below?.(row.original);
        return (
          <td key={cell.id} className={cn(place.className, !isFixed && "min-w-36")}>
            <button
              type="button"
              disabled={!onPress}
              aria-expanded={expands ? isOpen : undefined}
              onClick={onPress}
              className={cn(OPEN, "block w-full disabled:cursor-default")}
            >
              {/* Many names in a series start the same, so a phone shows two lines. */}
              <span
                className={cn(
                  "font-medium",
                  isFixed ? "block truncate" : "line-clamp-2 leading-tight wrap-anywhere",
                  !isFixed && !layout.isNarrow && "line-clamp-1",
                )}
              >
                <FlexRender cell={cell} />
              </span>
            </button>
            {(below !== undefined || words !== "") && (
              <div
                className={cn(
                  "flex items-center gap-x-1.5 gap-y-1 overflow-hidden text-xs text-muted-foreground",
                  !isFixed && "mt-0.5",
                  !isFixed && layout.isNarrow && "flex-wrap",
                )}
              >
                {below}
                {words !== "" && (
                  <span className={cn("tabular-nums", layout.isNarrow && !isFixed ? "line-clamp-2" : "truncate")}>
                    {words}
                  </span>
                )}
              </div>
            )}
          </td>
        );
      })}
      {layout.actions > 0 && (
        <td
          className="relative ml-auto flex shrink-0 justify-end p-0"
          style={layout.isNarrow && !isFixed ? undefined : { width: `${layout.actions}rem` }}
        >
          {actions}
        </td>
      )}
    </tr>
  );
}

/** What the line below the name says: the words of the name, and then of each column without room. */
function wordsOf<T extends RowData>(row: Row<Features, T>, withoutRoom: string[]): string {
  const cells = row.getAllCellsByColumnId();
  const metas = row.getAllCells().map(({ column }) => column.columnDef.meta);
  const ofName = metas.find((meta) => meta?.isName)?.words?.(row.original) ?? "";
  // A line ends between two facts, and not in one.
  const others = withoutRoom.map((id) =>
    (cells[id]?.column.columnDef.meta?.words?.(row.original) ?? "").replaceAll(" ", "\u00A0"),
  );
  return [ofName, ...others].filter(Boolean).join(" · ");
}
