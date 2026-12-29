import { cn } from "cn";
import { ShuffleIcon } from "lucide-react";

import { formatBpm, formatLength } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import type { Row } from "@/courses/stages";

type StageRowProps = {
  number: number;
  row: Row;
  /** The path of the open chart. */
  open: string | undefined;
  onOpen: (chart: string) => void;
};

/** One place of a course. A press opens its chart, if it is known which one. */
export function StageRow({ number, row, open, onOpen }: StageRowProps) {
  const { name, about, isSurprise, min, max, difficulty, chart } = row;
  const isOpen = chart !== undefined && chart.path === open;
  return (
    <li>
      <button
        type="button"
        disabled={!chart}
        aria-current={isOpen}
        onClick={() => chart && onOpen(chart.path)}
        className={cn(
          "wheel flex min-h-12 w-full items-center gap-3 border-b px-3 py-1.5 text-left outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring enabled:cursor-pointer",
          isOpen
            ? "bg-accent text-accent-foreground shadow-glow outline-2 -outline-offset-2 outline-ring"
            : "enabled:hover:bg-muted",
        )}
      >
        <span className="w-6 shrink-0 text-right text-muted-foreground tabular-nums">{number}</span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2 font-medium">
            {isSurprise && <ShuffleIcon className="size-4 shrink-0 text-primary" />}
            <span className="truncate">{name}</span>
          </span>
          {about && <span className="block truncate text-xs text-muted-foreground">{about}</span>}
        </span>
        {chart && (
          <span className="hidden gap-4 text-muted-foreground tabular-nums md:flex">
            <span>{formatBpm(chart)}</span>
            <span>{formatLength(chart)}</span>
          </span>
        )}
        {chart && max !== undefined && difficulty !== undefined ? (
          <LevelChip difficulty={difficulty} level={max} />
        ) : (
          <span className="w-14 shrink-0 text-center font-display text-lg text-muted-foreground tabular-nums">
            {min === max ? min : `${min}-${max}`}
          </span>
        )}
      </button>
    </li>
  );
}

/** The levels from start to end, so that a warm-up and a hard part are easy to see. The rows below say the same. */
export function StageBars({ rows }: { rows: Row[] }) {
  const top = Math.max(1, ...rows.map(({ max }) => max ?? 0));
  return (
    <div aria-hidden className="flex h-20 shrink-0 items-end gap-0.5 rounded-lg border bg-card px-3 pt-2">
      {rows.map(({ max, isSurprise }, index) => (
        <div
          key={index}
          style={{ height: `${((max ?? 0) / top) * 100}%` }}
          className={cn(
            "min-h-1 max-w-12 flex-1 rounded-t-sm",
            isSurprise ? "border border-b-0 border-dashed border-primary" : "bg-primary",
          )}
        />
      ))}
    </div>
  );
}
