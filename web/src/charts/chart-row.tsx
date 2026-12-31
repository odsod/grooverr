import { cn } from "cn";
import { memo } from "react";

import { formatBpm, formatLength, formatMovement } from "@/charts/format";
import { HeartButton } from "@/components/heart-button";
import { LevelChip } from "@/components/level-chip";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";

/** The height of a row. The list needs it before it draws one. */
export const ROW_HEIGHT = 48;

/** The columns of the list. On a phone, only the level, the song and the heart. */
export const COLUMNS =
  "grid grid-cols-[3.5rem_minmax(0,1fr)_2.25rem] items-center gap-3 px-3 md:grid-cols-[3.5rem_5.75rem_minmax(0,1fr)_5rem_4rem_4rem_2.25rem]";

type ChartRowProps = {
  chart: Chart;
  isOpen: boolean;
  heart: boolean;
  /** Not there if the user has no player. */
  onHeart: ((chart: Chart, on: boolean) => void) | undefined;
  onOpen: (chart: Chart) => void;
};

/** One chart in the list. */
export const ChartRow = memo(function ChartRow({ chart, isOpen, heart, onHeart, onOpen }: ChartRowProps) {
  const [steps] = chart.steps;
  return (
    <div
      aria-current={isOpen}
      className={cn(
        COLUMNS,
        "wheel relative h-full border-b",
        isOpen
          ? "bg-accent text-accent-foreground shadow-glow outline-2 -outline-offset-2 outline-ring"
          : "hover:bg-muted",
      )}
    >
      {steps && <LevelChip difficulty={steps.difficulty} level={steps.level} />}
      <span className="hidden text-right tabular-nums md:block">{formatMovement(chart)}</span>
      {/* The button covers the row, so that a press anywhere opens the chart. */}
      <button
        type="button"
        onClick={() => onOpen(chart)}
        className="min-w-0 cursor-pointer text-left outline-none after:absolute after:inset-0 after:rounded-[inherit] focus-visible:after:outline-2 focus-visible:after:outline-ring"
      >
        <span className="block truncate font-medium">{chart.displayName}</span>
        <span className="block truncate text-xs text-muted-foreground">{chart.artist}</span>
      </button>
      <span className="hidden text-right tabular-nums md:block">{formatBpm(chart)}</span>
      <span className="hidden text-right tabular-nums md:block">{formatLength(chart)}</span>
      <span className="hidden text-right tabular-nums md:block">{chart.stats?.peakNotesPerSecond.toFixed(1)}</span>
      {onHeart && (
        <HeartButton on={heart} name={chart.displayName} onClick={() => onHeart(chart, !heart)} className="relative" />
      )}
    </div>
  );
});
