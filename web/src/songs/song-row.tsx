import { createColumnHelper, type Row } from "@tanstack/react-table";
import { cn } from "cn";
import { useEffect, useRef } from "react";

import { formatBpm, formatLength, known, UNKNOWN } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import { LEVEL_CLASS, LevelPlaces, LEVELS_WIDTH } from "@/components/level-places";
import { added } from "@/components/table/added";
import type { Features } from "@/components/table/features";
import { playCount } from "@/components/table/play-count";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { type TableLayout, useColumns } from "@/components/table/use-columns";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import type { Selection } from "@/selection/use-selection";
import { bitrateText, formatText } from "@/songs/audio";
import { isOpened } from "@/songs/open-search";
import { simfileText } from "@/songs/simfile";
import { statColumns } from "@/songs/song-stats";
import { type SongWithCharts, stepsIn } from "@/songs/songs";
import { firstOf, fits, type SongLine, useOpenSong } from "@/songs/use-open-song";

type SongTableOptions = Omit<SongLine, keyof SongWithCharts> & {
  songs: SongWithCharts[];
  /** Says the pack, in a list with songs of many. */
  withPack?: boolean;
  /** Which songs are selected. Not set if this table cannot select. */
  selection?: Selection | undefined;
};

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
  ...statColumns(),
  helper.accessor(({ song }) => song.genre, {
    id: "genre",
    header: "Genre",
    meta: { width: 8, isExtra: true, words: ({ song }) => song.genre },
    cell: ({ getValue }) => <span className="block truncate">{getValue()}</span>,
  }),
  helper.accessor(({ song }) => formatText(song), {
    id: "audio_format",
    header: "Music",
    meta: { width: 6, isExtra: true, title: "The format of the music", words: ({ song }) => formatText(song) },
  }),
  helper.accessor(({ song }) => (song.audioBitrateKbps > 0 ? String(song.audioBitrateKbps) : UNKNOWN), {
    id: "audio_bitrate_kbps",
    header: "Bitrate",
    meta: {
      width: 4.5,
      align: "right",
      isExtra: true,
      title: "The kilobits in each second of the music, on average",
      words: ({ song }) => bitrateText(song),
    },
  }),
  helper.accessor(({ song }) => simfileText(song), {
    id: "simfile_format",
    header: "Simfile",
    meta: { width: 4.5, isExtra: true, title: "The format of the simfile", words: ({ song }) => simfileText(song) },
  }),
  added(({ song }: SongLine) => song.createTime),
]);

/** The table of songs of the library, the same in a pack, a search and Picks. */
export function useSongTable({ songs, withPack = false, selection, ...rest }: SongTableOptions) {
  return useColumns({
    kind: "songs",
    columns: COLUMNS,
    missing: withPack ? [] : ["pack_display_name"],
    rows: songs.map((each) => ({ ...each, ...rest })),
    getRowId: ({ song }) => song.path,
    actions: 0,
    selection,
  });
}

/** Songs without parts. */
export function SongTable({ name, ...options }: SongTableOptions & { name: string }) {
  const { table, layout, menu, measure } = useSongTable(options);
  const { selection } = options;
  return (
    <Table ref={measure} aria-label={name}>
      <TableHeading table={table} layout={layout} menu={menu} selection={selection} />
      <tbody className="block">
        {table.getRowModel().rows.map((row) => (
          <SongRow key={row.id} row={row} layout={layout} selection={selection} />
        ))}
      </tbody>
    </Table>
  );
}

type SongRowProps = { row: Row<Features, SongLine>; layout: TableLayout; selection?: Selection | undefined };

/** A song with all its levels. */
export function SongRow({ row, layout, selection }: SongRowProps) {
  const line = row.original;
  const { charts, open } = line;
  const openSong = useOpenSong(line);
  const isOpen = charts.some((chart) => isOpened(open, line.song.path, chart.path));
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
      onPress={openSong}
      select={selection?.chosen && { isOn: selection.chosen.has(row.id), onPress: () => selection.onSelect(row.id) }}
      isFixed
      // The margin is as high as the names of the series and the pack, which stay above the songs.
      className="scroll-mt-23 [content-visibility:auto]"
    />
  );
}

/** A song that cannot be read says why. */
function whyEmpty({ problems }: Song): string {
  return problems.map(({ message }) => message).join(" ") || "No steps in this style";
}

function SongLevels({ line }: { line: SongLine }) {
  const { song, charts, open, onOpen } = line;
  if (charts.length === 0) return <span className="text-muted-foreground">{whyEmpty(song)}</span>;
  const levels = charts.flatMap((chart) => {
    const steps = stepsIn(song, chart);
    if (!steps) return [];
    const { difficulty, level } = steps;
    const chip = (
      <button
        type="button"
        aria-current={isOpened(open, song.path, chart.path)}
        onClick={() => onOpen({ chart: chart.path, song: song.path })}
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
