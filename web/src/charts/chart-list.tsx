import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef } from "react";

import { CHART_COLUMNS, ChartRow } from "@/charts/chart-row";
import { Table, TableHeading } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Selection } from "@/selection/use-selection";

/** In pixels. The list needs them before it draws a row. */
const ROW_HEIGHT = 48;
const HEADING_HEIGHT = 32;
const PLACE = "absolute inset-x-0 top-0";

/** The next charts are asked for when so few are left, so that nobody waits while they scroll. */
const AHEAD = 100;

type ChartListProps = {
  /** Those that are loaded, from the first one on. */
  charts: Chart[];
  /** How many there are, also those that are not loaded. */
  total: number;
  open: string | undefined;
  hearts: ReadonlySet<string> | undefined;
  /** Without `onSort`, the order cannot change. */
  sort?: string | undefined;
  onSort?: (sort: string) => void;
  onHeart: ((chart: Chart, on: boolean) => void) | undefined;
  onOpen: (chart: Chart) => void;
  /** Which charts are selected. Not set if this list cannot select. */
  selection?: Selection;
  /** Asks for the next charts. Not there while they come, or if there are no more. */
  onMore: (() => void) | undefined;
};

/** Many charts. Only those that show are in the page, so that the length of the list does not matter. */
export function ChartList(props: ChartListProps) {
  const { charts, total, open, hearts, sort, onSort, onHeart, onOpen, selection, onMore } = props;
  const scroller = useRef<HTMLDivElement>(null);
  const { table, layout, menu, measure } = useColumns({
    kind: "charts",
    columns: CHART_COLUMNS,
    rows: charts,
    getRowId: ({ path }) => path,
    actions: 2.25,
    selection,
    orderBy: sort,
    onOrderBy: onSort,
  });
  const rows = useVirtualizer({
    count: total,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
    // The heading stays above the rows.
    scrollMargin: HEADING_HEIGHT,
    scrollPaddingStart: HEADING_HEIGHT,
  });
  const items = rows.getVirtualItems();

  const last = items.at(-1)?.index ?? 0;
  useEffect(() => {
    if (last + AHEAD >= charts.length) onMore?.();
  }, [last, charts.length, onMore]);

  const openIndex = charts.findIndex((chart) => chart.path === open);
  useEffect(() => {
    if (openIndex >= 0) rows.scrollToIndex(openIndex);
  }, [openIndex, rows]);

  const lines = table.getRowModel().rows;
  return (
    <div
      ref={scroller}
      data-testid="charts"
      className="min-h-0 flex-1 overflow-y-auto overscroll-contain rounded-lg border bg-card text-card-foreground"
    >
      <Table ref={measure} aria-label="Charts" aria-rowcount={total + 1}>
        <TableHeading
          table={table}
          layout={layout}
          menu={menu}
          selection={selection}
          className="sticky top-0 z-10 bg-card"
        />
        <tbody className="relative block" style={{ height: rows.getTotalSize() }}>
          {items.map(({ index, start }) => {
            const line = lines[index];
            const top = start - HEADING_HEIGHT;
            if (!line)
              return (
                <tr
                  key={index}
                  className={`block ${PLACE}`}
                  style={{ height: ROW_HEIGHT, transform: `translateY(${top}px)` }}
                >
                  <td className="block p-2">
                    <output aria-label="Loading" className="block h-7 animate-pulse rounded-md bg-muted" />
                  </td>
                </tr>
              );
            return (
              <ChartRow
                key={index}
                row={line}
                layout={layout}
                isOpen={line.id === open}
                isSelected={selection?.chosen?.has(line.id)}
                onSelect={selection?.onSelect}
                heart={hearts?.has(line.id) ?? false}
                onHeart={onHeart}
                onOpen={onOpen}
                className={PLACE}
                top={top}
                height={ROW_HEIGHT}
              />
            );
          })}
        </tbody>
      </Table>
    </div>
  );
}
