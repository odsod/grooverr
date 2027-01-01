import { createColumnHelper, type Row } from "@tanstack/react-table";
import { cn } from "cn";
import { useEffect, useRef } from "react";

import { formatBpm, formatLength, known } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { type TableLayout, useColumns } from "@/components/table/use-columns";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { type SongWithCharts, stepsIn } from "@/songs/songs";
import { useOpenDifficulty } from "@/songs/use-open-difficulty";

type SongTableOptions = {
  songs: SongWithCharts[];
  /** The path of the open chart, also if it is not of these songs. */
  open: string | undefined;
  onOpen: (chart: string) => void;
  /** Says the pack, in a list with songs of many. */
  withPack?: boolean;
  /** Levels outside these are pale. */
  levels?: { min?: number | undefined; max?: number | undefined };
};

type SongLine = SongWithCharts & Omit<SongTableOptions, "songs">;

const helper = createColumnHelper<Features, SongLine>();

/** The BPM and the length are those of the first level, because most songs have one for all. */
const textOf = (format: (chart: Chart) => string) => (line: SongLine) => {
  const first = firstOf(line);
  return first ? format(first) : "";
};
const bpm = textOf(formatBpm);
const length = textOf(formatLength);

const COLUMNS = helper.columns([
  helper.accessor(({ song }) => song.displayName, {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: {
      width: 12,
      isName: true,
      words: ({ song, withPack }) => [song.artist, withPack && song.packDisplayName].filter(Boolean).join(" · "),
    },
    cell: ({ row }) => {
      const { displayName, subtitle } = row.original.song;
      return (
        <>
          {displayName}
          {subtitle && <span className="font-normal text-muted-foreground"> {subtitle}</span>}
        </>
      );
    },
  }),
  helper.display({
    id: "levels",
    header: "Levels",
    enableHiding: false,
    meta: { width: 10.5 },
    cell: ({ row }) => <SongLevels line={row.original} />,
  }),
  helper.accessor(bpm, {
    id: "max_bpm",
    header: "BPM",
    meta: { width: 5, align: "right", words: (line) => known(bpm(line), `${bpm(line)} BPM`) },
  }),
  helper.accessor(length, {
    id: "length_seconds",
    header: "Length",
    meta: { width: 4, align: "right", words: (line) => known(length(line), length(line)) },
  }),
]);

/** The table of songs of the library, the same in a pack, a search and Picks. */
export function useSongTable({ songs, ...rest }: SongTableOptions) {
  return useColumns({
    kind: "songs",
    columns: COLUMNS,
    rows: songs.map((each) => ({ ...each, ...rest })),
    getRowId: ({ song }) => song.path,
    actions: 0,
  });
}

/** Songs without parts. */
export function SongTable({ name, ...options }: SongTableOptions & { name: string }) {
  const { table, layout, menu, measure } = useSongTable(options);
  return (
    <Table ref={measure} aria-label={name}>
      <TableHeading table={table} layout={layout} menu={menu} />
      <tbody className="block">
        {table.getRowModel().rows.map((row) => (
          <SongRow key={row.id} row={row} layout={layout} />
        ))}
      </tbody>
    </Table>
  );
}

/**
 * A song with all its levels. A press on the row opens the difficulty that is open now, as on the wheel, or else the lowest
 * level that fits.
 */
export function SongRow({ row, layout }: { row: Row<Features, SongLine>; layout: TableLayout }) {
  const line = row.original;
  const { song, charts, open, onOpen } = line;
  const first = firstOf(line);
  const openDifficulty = useOpenDifficulty(open);
  const openSong = () => {
    const difficulty = openDifficulty();
    const same = charts.find((chart) => fits(line, chart) && stepsIn(song, chart)?.difficulty === difficulty);
    const next = same ?? first;
    if (next) onOpen(next.path);
  };
  const isOpen = charts.some((chart) => chart.path === open);
  const place = useRef<HTMLTableRowElement>(null);
  useEffect(() => {
    if (isOpen) place.current?.scrollIntoView({ block: "nearest" });
  }, [isOpen]);
  return (
    <TableRow
      ref={place}
      row={row}
      layout={layout}
      isOpen={isOpen}
      onPress={first && openSong}
      isFixed
      // The margin is as high as the names of the series and the pack, which stay above the songs.
      className="scroll-mt-23 [content-visibility:auto]"
    />
  );
}

function fits({ song, levels = {} }: SongLine, chart: Chart): boolean {
  const level = stepsIn(song, chart)?.level ?? 0;
  return level >= (levels.min ?? 0) && level <= (levels.max ?? Infinity);
}

function firstOf(line: SongLine): Chart | undefined {
  return line.charts.find((chart) => fits(line, chart)) ?? line.charts[0];
}

/** Each difficulty has its own place, so that a person can read down one. A song can have many edits, so they go below. */
const PLACES: Record<Difficulty, string> = {
  [Difficulty.DIFFICULTY_UNSPECIFIED]: "",
  [Difficulty.BEGINNER]: "col-start-1",
  [Difficulty.EASY]: "col-start-2",
  [Difficulty.MEDIUM]: "col-start-3",
  [Difficulty.HARD]: "col-start-4",
  [Difficulty.CHALLENGE]: "col-start-5",
  [Difficulty.EDIT]: "",
};

function SongLevels({ line }: { line: SongLine }) {
  const { song, charts, open, onOpen } = line;
  if (charts.length === 0) return <span className="text-muted-foreground">No steps in this style</span>;
  const buttonsOf = (isEdit: boolean) =>
    charts.map((chart) => {
      const steps = stepsIn(song, chart);
      if (!steps || (steps.difficulty === Difficulty.EDIT) !== isEdit) return null;
      return (
        <button
          key={chart.path}
          type="button"
          aria-current={chart.path === open}
          onClick={() => onOpen(chart.path)}
          className={cn(
            "flex w-10 cursor-pointer rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring",
            PLACES[steps.difficulty],
            !fits(line, chart) && "opacity-30",
          )}
        >
          <LevelChip difficulty={steps.difficulty} level={steps.level} className="w-10 text-base" />
        </button>
      );
    });
  return (
    <div className="relative">
      <div className="grid grid-flow-row-dense grid-cols-[repeat(5,2rem)]">{buttonsOf(false)}</div>
      <div className="grid grid-cols-[repeat(5,2rem)]">{buttonsOf(true)}</div>
    </div>
  );
}
