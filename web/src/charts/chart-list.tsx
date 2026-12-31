import { useVirtualizer } from "@tanstack/react-virtual";
import { cn } from "cn";
import { useEffect, useRef } from "react";

import { ChartRow, COLUMNS, ROW_HEIGHT } from "@/charts/chart-row";
import { MovementHint } from "@/charts/movement-hint";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { ChartSort, SortField } from "@/library/search";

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
  sort?: ChartSort | undefined;
  onSort?: (sort: ChartSort) => void;
  onHeart: ((chart: Chart, on: boolean) => void) | undefined;
  onOpen: (chart: Chart) => void;
  /** Asks for the next charts. Not there while they come, or if there are no more. */
  onMore: (() => void) | undefined;
};

/** Many charts. Only those that show are in the page, so that the length of the list does not matter. */
export function ChartList({ charts, total, open, hearts, sort, onSort, onHeart, onOpen, onMore }: ChartListProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const rows = useVirtualizer({
    count: total,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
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

  return (
    <div className="flex min-h-0 flex-1 flex-col rounded-lg border bg-card text-card-foreground">
      <div className={`${COLUMNS} h-8 shrink-0 border-b text-xs text-muted-foreground`}>
        <SortButton name="Level" field="level" sort={sort} onSort={onSort} />
        <div className="hidden items-center justify-end gap-1 md:flex">
          <SortButton name="Plays like" field="stats.movement_rating" sort={sort} onSort={onSort} />
          <MovementHint />
        </div>
        <SortButton name="Song" field="display_name" sort={sort} onSort={onSort} />
        <SortButton name="BPM" field="max_bpm" sort={sort} onSort={onSort} className="hidden text-right md:block" />
        <SortButton
          name="Length"
          field="length_seconds"
          sort={sort}
          onSort={onSort}
          className="hidden text-right md:block"
        />
        <SortButton
          name="Peak"
          title="The most notes in one second"
          field="stats.peak_notes_per_second"
          sort={sort}
          onSort={onSort}
          className="hidden text-right md:block"
        />
      </div>
      <div ref={scroller} data-testid="charts" className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
        <ul className="relative" style={{ height: rows.getTotalSize() }}>
          {items.map(({ index, start }) => {
            const chart = charts[index];
            return (
              <li
                key={index}
                aria-setsize={total}
                aria-posinset={index + 1}
                className="absolute inset-x-0 top-0 p-px"
                style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
              >
                {chart ? (
                  <ChartRow
                    chart={chart}
                    isOpen={chart.path === open}
                    heart={hearts?.has(chart.path) ?? false}
                    onHeart={onHeart}
                    onOpen={onOpen}
                  />
                ) : (
                  <div className="m-2 h-7 animate-pulse rounded-md bg-muted" />
                )}
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}

type SortButtonProps = {
  name: string;
  title?: string;
  field: SortField;
  sort: ChartSort | undefined;
  onSort: ((sort: ChartSort) => void) | undefined;
  className?: string;
};

/** The name of a column. A press sorts by it, and one more turns the order around. */
function SortButton({ name, title, field, sort, onSort, className }: SortButtonProps) {
  if (!onSort)
    return (
      <span title={title} className={className}>
        {name}
      </span>
    );
  const isUp = sort === field;
  const isDown = sort === `-${field}`;
  return (
    <button
      type="button"
      title={title}
      onClick={() => onSort(isUp ? `-${field}` : field)}
      className={cn(
        "cursor-pointer text-left whitespace-nowrap outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring",
        (isUp || isDown) && "text-foreground",
        className,
      )}
    >
      {name} {isUp && "↑"}
      {isDown && "↓"}
    </button>
  );
}
