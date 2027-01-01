import { createColumnHelper, type Row } from "@tanstack/react-table";
import { cn } from "cn";
import { useEffect, useRef } from "react";

import { formatBpm, formatLength, known } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import { LEVEL_CLASS, LevelPlaces, LEVELS_WIDTH } from "@/components/level-places";
import { added } from "@/components/table/added";
import type { Features } from "@/components/table/features";
import { playCount } from "@/components/table/play-count";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { type TableLayout, useColumns } from "@/components/table/use-columns";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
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

type SongLine = SongWithCharts & Omit<SongTableOptions, "songs" | "withPack">;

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
      words: ({ song }) => song.artist,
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
    meta: { width: LEVELS_WIDTH },
    cell: ({ row }) => <SongLevels line={row.original} />,
  }),
  helper.accessor(({ song }) => song.packDisplayName, {
    id: "pack_display_name",
    header: "Pack",
    meta: { width: 11, words: ({ song }) => song.packDisplayName },
    cell: ({ getValue }) => <span className="line-clamp-2">{getValue()}</span>,
  }),
  playCount(({ song }: SongLine) => song.playCount),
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
  helper.accessor(({ song }) => song.genre, {
    id: "genre",
    header: "Genre",
    meta: { width: 8, isExtra: true, words: ({ song }) => song.genre },
    cell: ({ getValue }) => <span className="block truncate">{getValue()}</span>,
  }),
  added(({ song }: SongLine) => song.createTime),
]);

/** The table of songs of the library, the same in a pack, a search and Picks. */
export function useSongTable({ songs, withPack = false, ...rest }: SongTableOptions) {
  return useColumns({
    kind: "songs",
    columns: COLUMNS,
    missing: withPack ? [] : ["pack_display_name"],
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

function SongLevels({ line }: { line: SongLine }) {
  const { song, charts, open, onOpen } = line;
  if (charts.length === 0) return <span className="text-muted-foreground">No steps in this style</span>;
  const levels = charts.flatMap((chart) => {
    const steps = stepsIn(song, chart);
    if (!steps) return [];
    const { difficulty, level } = steps;
    const chip = (
      <button
        type="button"
        aria-current={chart.path === open}
        onClick={() => onOpen(chart.path)}
        className={cn(
          "flex w-10 cursor-pointer rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring",
          !fits(line, chart) && "opacity-30",
        )}
      >
        <LevelChip difficulty={difficulty} level={level} className={LEVEL_CLASS} />
      </button>
    );
    return { key: chart.path, difficulty, chip };
  });
  return (
    <div className="relative">
      <LevelPlaces levels={levels} />
    </div>
  );
}
