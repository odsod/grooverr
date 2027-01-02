import { createColumnHelper, type Row } from "@tanstack/react-table";
import { memo } from "react";

import { formatBpm, formatLength, formatMean, formatMovement, known, UNKNOWN } from "@/charts/format";
import { MovementHint } from "@/charts/movement-hint";
import { HeartButton } from "@/components/heart-button";
import { LevelChip } from "@/components/level-chip";
import type { Features } from "@/components/table/features";
import { playCount } from "@/components/table/play-count";
import { TableRow } from "@/components/table/table";
import type { TableLayout } from "@/components/table/use-columns";
import type { Chart, Chart_Stats } from "@/gen/api/grooverr/v1/chart_pb";

const helper = createColumnHelper<Features, Chart>();

/** A count of the steps, for who wants it. */
function countColumn(field: string, header: string, unit: string, countOf: (stats: Chart_Stats) => number) {
  const textOf = ({ stats }: Chart) => (stats ? countOf(stats).toLocaleString("en") : "");
  return helper.accessor((chart) => textOf(chart) || UNKNOWN, {
    id: `stats.${field}`,
    header,
    enableSorting: false,
    meta: {
      width: 5,
      align: "right",
      isExtra: true,
      words: (chart) => known(textOf(chart), `${textOf(chart)} ${unit}`),
    },
  });
}

export const CHART_COLUMNS = helper.columns([
  helper.accessor(({ steps: [steps] }) => String(steps?.level ?? ""), {
    id: "level",
    header: "Level",
    enableHiding: false,
    meta: { width: 3.5 },
    cell: ({ row }) => {
      const [steps] = row.original.steps;
      return steps && <LevelChip difficulty={steps.difficulty} level={steps.level} />;
    },
  }),
  helper.accessor("displayName", {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: { width: 12, isName: true, words: ({ artist }) => artist },
  }),
  helper.accessor(formatMovement, {
    id: "stats.movement_rating",
    header: "Plays like",
    meta: {
      width: 5.75,
      align: "right",
      hint: <MovementHint />,
      words: (chart) => known(formatMovement(chart), `plays like ${formatMovement(chart)}`),
    },
  }),
  playCount((chart: Chart) => chart.playCount),
  helper.accessor(formatBpm, {
    id: "max_bpm",
    header: "BPM",
    meta: { width: 5, align: "right", words: (chart) => known(formatBpm(chart), `${formatBpm(chart)} BPM`) },
  }),
  helper.accessor(formatLength, {
    id: "length_seconds",
    header: "Length",
    meta: { width: 4, align: "right", words: (chart) => known(formatLength(chart), formatLength(chart)) },
  }),
  helper.accessor(formatMean, {
    id: "stats.mean_notes_per_second",
    header: "Average",
    meta: {
      width: 4.5,
      align: "right",
      title: "The notes per second on average, from the first step to the last",
      words: (chart) => known(formatMean(chart), `average ${formatMean(chart)}`),
    },
  }),
  helper.accessor((chart) => peakText(chart) || UNKNOWN, {
    id: "stats.peak_notes_per_second",
    header: "Peak",
    meta: {
      width: 4,
      align: "right",
      title: "The most notes in one second",
      words: (chart) => known(peakText(chart) || UNKNOWN, `peak ${peakText(chart)}`),
    },
  }),
  helper.accessor(({ steps: [steps] }) => steps?.stepArtists.join(", ") ?? "", {
    id: "steps.step_artists",
    header: "Step artist",
    enableSorting: false,
    meta: { width: 9, isExtra: true, words: ({ steps: [steps] }) => steps?.stepArtists.join(", ") ?? "" },
    cell: ({ getValue }) => <span className="block truncate">{getValue()}</span>,
  }),
  countColumn("step_count", "Steps", "steps", ({ stepCount }) => stepCount),
  countColumn("timed_stream_measure_count", "Stream", "measures of stream", (stats) => stats.timedStreamMeasureCount),
  countColumn("jump_count", "Jumps", "jumps", ({ jumpCount }) => jumpCount),
  countColumn("crossover_count", "Crossovers", "crossovers", ({ crossoverCount }) => crossoverCount),
]);

function peakText({ stats }: Chart): string {
  return stats?.peakNotesPerSecond.toFixed(1) ?? "";
}

type ChartRowProps = {
  row: Row<Features, Chart>;
  layout: TableLayout;
  isOpen: boolean;
  heart: boolean;
  /** Not set while nobody selects. */
  isSelected: boolean | undefined;
  onSelect: ((id: string) => void) | undefined;
  /** Not there if the user has no player. */
  onHeart: ((chart: Chart, on: boolean) => void) | undefined;
  onOpen: (chart: Chart) => void;
  className: string;
  /** In pixels, from the first row. */
  top: number;
  height: number;
};

/** One chart in the list. A list has thousands, and each scroll draws it again. */
export const ChartRow = memo(function ChartRow(props: ChartRowProps) {
  const { row, layout, isOpen, isSelected, onSelect, heart, onHeart, onOpen, className, top, height } = props;
  const chart = row.original;
  return (
    <TableRow
      row={row}
      layout={layout}
      isOpen={isOpen}
      onPress={() => onOpen(chart)}
      select={
        isSelected === undefined || !onSelect ? undefined : { isOn: isSelected, onPress: () => onSelect(chart.path) }
      }
      isFixed
      className={className}
      style={{ height, transform: `translateY(${top}px)` }}
      actions={<HeartButton on={heart} name={chart.displayName} onChange={onHeart && ((on) => onHeart(chart, on))} />}
    />
  );
});
