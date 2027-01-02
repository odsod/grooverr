import { Link } from "@tanstack/react-router";
import { FlexRender, type ReactTable, type Row, type RowData } from "@tanstack/react-table";
import { cn } from "cn";
import { ChevronRightIcon, ListChecksIcon } from "lucide-react";
import { type ComponentProps, type CSSProperties, Fragment, type ReactNode, type Ref } from "react";

import { OPEN } from "@/components/row";
import { ColumnMenu, type ColumnMenuProps } from "@/components/table/column-menu";
import type { Features } from "@/components/table/features";
import { SelectBox } from "@/components/table/select-box";
import type { TableLayout } from "@/components/table/use-columns";
import { Button } from "@/components/ui/button";
import type { DiscoverSearch } from "@/discover/search";
import type { Selection } from "@/selection/use-selection";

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
  /** Which rows are selected. Not set if this table cannot select. */
  selection?: Selection | undefined;
  className?: string;
};

/** The names of the columns. A press sorts by one, and one more turns the order around. */
export function TableHeading<T extends RowData>(props: TableHeadingProps<T>) {
  const { table, layout, menu, expands, selection, className } = props;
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
        {selection?.chosen && (
          <th className="shrink-0 p-0">
            <SelectBox
              aria-label="Select all"
              title={selection.whyNotAll ?? "Select all"}
              disabled={selection.whyNotAll !== undefined}
              checked={selection.isAll}
              isSome={selection.chosen.size > 0 && !selection.isAll}
              onChange={selection.onAll}
            />
          </th>
        )}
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
        <th className="absolute right-2 flex gap-1 p-0 font-normal">
          {selection && (
            <Button
              variant="ghost"
              size="icon"
              aria-label="Select"
              title="Select many"
              aria-pressed={selection.chosen !== undefined}
              className="size-7 text-muted-foreground aria-pressed:bg-accent aria-pressed:text-primary"
              onClick={selection.onSwitch}
            >
              <ListChecksIcon />
            </Button>
          )}
          <ColumnMenu {...menu} />
        </th>
      </tr>
    </thead>
  );
}

type TableRowProps<T extends RowData> = {
  row: Row<Features, T>;
  layout: TableLayout;
  isOpen?: boolean;
  /** A press anywhere on the row. Not set if there is nothing to open. */
  onPress?: (() => void) | undefined;
  /** In the place of `onPress`: the packs in Discover that the row leads to. */
  link?: DiscoverSearch;
  /** It opens below itself, and not in a panel. */
  expands?: boolean;
  /** While rows are selected: if this one is, and a press on it in the place of `onPress`. */
  select?: { isOn: boolean; onPress: () => void } | undefined;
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
  const {
    row,
    layout,
    isOpen = false,
    onPress,
    link,
    expands = false,
    select,
    isFixed = false,
    actions,
    className,
    style,
    ref,
  } = props;
  const { words, below } = belowName(row, layout.withoutRoom);
  return (
    <tr
      ref={ref}
      style={style}
      aria-current={expands ? undefined : isOpen}
      className={cn(
        "relative flex min-h-12 items-center gap-3 border-b px-3",
        !isFixed && "py-1.5",
        // On a phone, the buttons go below a name that needs the room.
        !isFixed && layout.isNarrow && "flex-wrap gap-2",
        isOpen && !expands && "bg-accent text-accent-foreground shadow-glow outline-2 -outline-offset-2 outline-ring",
        select?.isOn && "bg-accent text-accent-foreground",
        !isOpen && !select?.isOn && "hover:bg-muted",
        className,
      )}
    >
      {expands && (
        <td className="shrink-0 p-0">
          <ChevronRightIcon className={cn("size-4 transition-transform", isOpen && "rotate-90")} />
        </td>
      )}
      {select && (
        // Above the press on the row, which does the same.
        <td className="relative z-1 shrink-0 p-0">
          <SelectBox aria-label={`Select ${nameOf(row)}`} checked={select.isOn} onChange={select.onPress} />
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
        return (
          <td key={cell.id} className={cn(place.className, !isFixed && "min-w-36")}>
            <Press link={link} aria-expanded={expands ? isOpen : undefined} onClick={select ? select.onPress : onPress}>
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
            </Press>
            {(below.length > 0 || words !== "") && (
              <div
                className={cn(
                  "flex items-center gap-x-1.5 gap-y-1 overflow-hidden text-xs text-muted-foreground",
                  !isFixed && "mt-0.5",
                  !isFixed && layout.isNarrow && "flex-wrap",
                )}
              >
                {below.map(({ id, node }) => (
                  <Fragment key={id}>{node}</Fragment>
                ))}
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

type PressProps = Pick<ComponentProps<"button">, "onClick" | "aria-expanded" | "children"> & {
  link: DiscoverSearch | undefined;
};

/** It covers the whole row. */
function Press({ link, children, ...props }: PressProps) {
  if (link)
    return (
      <Link to="/discover" search={{ show: "packs", ...link }} className={cn(OPEN, "block")}>
        {children}
      </Link>
    );
  return (
    <button
      type="button"
      disabled={!props.onClick}
      className={cn(OPEN, "block w-full disabled:cursor-default")}
      {...props}
    >
      {children}
    </button>
  );
}

function nameOf<T extends RowData>(row: Row<Features, T>): string {
  const name = row.getAllCells().find(({ column }) => column.columnDef.meta?.isName);
  const value = name?.getValue();
  return typeof value === "string" ? value : "";
}

/** What is below the name: that of the name itself, and then that of each column without room. */
function belowName<T extends RowData>(row: Row<Features, T>, withoutRoom: string[]) {
  const cells = row.getAllCellsByColumnId();
  const name = row.getAllCells().find(({ column }) => column.columnDef.meta?.isName)?.column;
  const columns = [name, ...withoutRoom.map((id) => cells[id]?.column)].filter((column) => column !== undefined);
  // A line ends between two facts, and not in one.
  const words = columns.map((column) => {
    const text = column.columnDef.meta?.words?.(row.original) ?? "";
    return column === name ? text : text.replaceAll(" ", "\u00A0");
  });
  const below = columns
    .map((column) => ({ id: column.id, node: column.columnDef.meta?.below?.(row.original) }))
    .filter(({ node }) => Boolean(node));
  return { words: words.filter(Boolean).join(" · "), below };
}
