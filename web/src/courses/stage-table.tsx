import { createColumnHelper } from "@tanstack/react-table";
import { cn } from "cn";
import { ShuffleIcon } from "lucide-react";

import { formatBpm, formatLength, known } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import type { Features } from "@/components/table/features";
import { playCount } from "@/components/table/play-count";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import type { Row } from "@/courses/stages";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Opened } from "@/songs/open-search";

type Stage = Row & { number: number };

const helper = createColumnHelper<Features, Stage>();

const textOf = (format: (chart: Chart) => string) => (stage: Stage) => (stage.chart ? format(stage.chart) : "");
const bpm = textOf(formatBpm);
const length = textOf(formatLength);

const COLUMNS = helper.columns([
  helper.accessor(({ number }) => String(number), {
    id: "number",
    header: "",
    enableHiding: false,
    meta: { width: 1.5, align: "right" },
    cell: ({ getValue }) => <span className="text-muted-foreground">{getValue()}</span>,
  }),
  helper.display({
    id: "level",
    header: "Level",
    enableHiding: false,
    meta: { width: 3.5 },
    cell: ({ row }) => {
      const { chart, min, max, difficulty } = row.original;
      if (chart && max !== undefined && difficulty !== undefined)
        return <LevelChip difficulty={difficulty} level={max} />;
      return (
        <span className="block text-center font-display text-lg text-muted-foreground tabular-nums">
          {min === max ? min : `${min}-${max}`}
        </span>
      );
    },
  }),
  helper.accessor("name", {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: { width: 12, isName: true, words: ({ about }) => about },
    cell: ({ row, getValue }) => (
      <span className="flex items-center gap-2">
        {row.original.isSurprise && <ShuffleIcon className="size-4 shrink-0 text-primary" />}
        <span className="truncate">{getValue()}</span>
      </span>
    ),
  }),
  helper.accessor(bpm, {
    id: "max_bpm",
    header: "BPM",
    meta: { width: 5, align: "right", words: (stage) => known(bpm(stage), `${bpm(stage)} BPM`) },
  }),
  helper.accessor(length, {
    id: "length_seconds",
    header: "Length",
    meta: { width: 4, align: "right", words: (stage) => known(length(stage), length(stage)) },
  }),
  playCount(({ chart }: Stage) => chart?.playCount),
]);

type StageTableProps = {
  stages: Row[];
  /** The path of the open chart. */
  open: string | undefined;
  onOpen: (next: Opened) => void;
};

/** The places of a course, in the order of play. A press opens the chart of one, if it is known which one. */
export function StageTable({ stages, open, onOpen }: StageTableProps) {
  const { table, layout, menu, measure } = useColumns({
    kind: "course-songs",
    columns: COLUMNS,
    rows: stages.map((stage, index) => ({ ...stage, number: index + 1 })),
    // The same song can come twice, so the place is what tells them apart.
    getRowId: ({ number }) => String(number),
    actions: 0,
  });
  return (
    <Table ref={measure} aria-label="Songs">
      <TableHeading table={table} layout={layout} menu={menu} />
      <tbody className="block">
        {table.getRowModel().rows.map((row) => {
          const { chart, song } = row.original;
          return (
            <TableRow
              key={row.id}
              row={row}
              layout={layout}
              isOpen={chart !== undefined && chart.path === open}
              onPress={chart && (() => onOpen({ chart: chart.path, song }))}
              isFixed
            />
          );
        })}
      </tbody>
    </Table>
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
