import { createColumnHelper, type Row } from "@tanstack/react-table";
import { memo } from "react";

import { formatBpm, formatLength, formatMovement, UNKNOWN } from "@/charts/format";
import { MovementHint } from "@/charts/movement-hint";
import { HeartButton } from "@/components/heart-button";
import { LevelChip } from "@/components/level-chip";
import type { Features } from "@/components/table/features";
import { TableRow } from "@/components/table/table";
import type { TableLayout } from "@/components/table/use-columns";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";

const helper = createColumnHelper<Features, Chart>();

/** Words for a narrow row, where a dash would say nothing. */
const known = (text: string, words: string) => (text === UNKNOWN ? "" : words);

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
]);

function peakText({ stats }: Chart): string {
  return stats?.peakNotesPerSecond.toFixed(1) ?? "";
}

type ChartRowProps = {
  row: Row<Features, Chart>;
  layout: TableLayout;
  isOpen: boolean;
  heart: boolean;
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
  const { row, layout, isOpen, heart, onHeart, onOpen, className, top, height } = props;
  const chart = row.original;
  return (
    <TableRow
      row={row}
      layout={layout}
      isOpen={isOpen}
      onPress={() => onOpen(chart)}
      isFixed
      className={className}
      style={{ height, transform: `translateY(${top}px)` }}
      actions={onHeart && <HeartButton on={heart} name={chart.displayName} onClick={() => onHeart(chart, !heart)} />}
    />
  );
});
