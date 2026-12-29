import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef } from "react";

import { ChartRow, COLUMNS, ROW_HEIGHT } from "@/charts/chart-row";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";

/** The next charts are asked for when so few are left, so that nobody waits while they scroll. */
const AHEAD = 100;

type ChartListProps = {
  /** Those that are loaded, from the first one on. */
  charts: Chart[];
  /** How many there are, also those that are not loaded. */
  total: number;
  open: string | undefined;
  hearts: ReadonlySet<string> | undefined;
  onHeart: ((chart: Chart, on: boolean) => void) | undefined;
  onOpen: (chart: Chart) => void;
  /** Asks for the next charts. Not there while they come, or if there are no more. */
  onMore: (() => void) | undefined;
};

/** Many charts. Only those that show are in the page, so that the length of the list does not matter. */
export function ChartList({ charts, total, open, hearts, onHeart, onOpen, onMore }: ChartListProps) {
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
        <span>Level</span>
        <span>Song</span>
        <span className="hidden text-right md:block">BPM</span>
        <span className="hidden text-right md:block">Length</span>
        <span className="hidden text-right md:block" title="The most notes in one second">
          Peak
        </span>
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
