import { isFieldSet } from "@bufbuild/protobuf";
import { createColumnHelper } from "@tanstack/react-table";
import { PauseIcon, PlayIcon } from "lucide-react";

import { bpmText, lengthText } from "@/charts/format";
import { counted } from "@/components/counted";
import { PacksLink } from "@/components/pack-row";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { Button } from "@/components/ui/button";
import { packOf } from "@/discover/format";
import { GetButton } from "@/discover/get-button";
import type { Opened } from "@/discover/publication-list";
import { SongLevels } from "@/discover/song-levels";
import { useNames, usePublicationsAt } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import { type PublicationSong, PublicationSongSchema } from "@/gen/api/grooverr/v1/publication_song_pb";
import { usePlayButton } from "@/preview/use-play";
import { usePreviewList } from "@/preview/use-preview-list";

export type OpenedSong = Pick<Opened, "song" | "onSong" | "onGet">;

type SongLine = {
  song: PublicationSong;
  /** Not set while it is read. */
  publication: Publication | undefined;
  artists: string;
};

const helper = createColumnHelper<Features, SongLine>();

const passesOf = ({ song }: SongLine) =>
  isFieldSet(song, PublicationSongSchema.field.arrowcloudWeeklyPlayCount) ? song.arrowcloudWeeklyPlayCount : undefined;
const bpmOf = ({ song }: SongLine) => (isFieldSet(song, PublicationSongSchema.field.minBpm) ? bpmText(song) : "");
const lengthOf = ({ song }: SongLine) =>
  isFieldSet(song, PublicationSongSchema.field.lengthSeconds) ? lengthText(song.lengthSeconds) : "";

const COLUMNS = helper.columns([
  helper.display({
    id: "play",
    header: "",
    enableHiding: false,
    meta: { width: 2.25 },
    cell: ({ row }) => <PlayButton song={row.original.song} />,
  }),
  helper.accessor(({ song }) => song.displayName, {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: { width: 12, isName: true, words: ({ song }) => song.artist },
  }),
  helper.accessor(({ publication }) => publication?.displayName ?? "", {
    id: "publication",
    header: "Pack",
    meta: { width: 11, below: ({ publication }) => <PackOf publication={publication} /> },
    cell: ({ row }) => <PackOf publication={row.original.publication} />,
  }),
  helper.display({
    id: "levels",
    header: "Levels",
    meta: {
      width: 11,
      below: ({ song }) => (
        <span className="basis-full">
          <SongLevels song={song} />
        </span>
      ),
    },
    cell: ({ row }) => <SongLevels song={row.original.song} hasPlaces />,
  }),
  helper.accessor((line) => passesOf(line)?.toLocaleString("en") ?? "", {
    id: "arrowcloud_weekly_play_count",
    header: "Passed this week",
    meta: {
      width: 7,
      align: "right",
      words: (line) => {
        const passes = passesOf(line);
        return passes ? `passed ${counted(passes, "time")} this week` : "";
      },
    },
  }),
  helper.accessor(bpmOf, {
    id: "max_bpm",
    header: "BPM",
    meta: { width: 5, align: "right", words: (line) => bpmOf(line) && `${bpmOf(line)} BPM` },
  }),
  helper.accessor(lengthOf, {
    id: "length_seconds",
    header: "Length",
    meta: { width: 4, align: "right", isExtra: true, words: lengthOf },
  }),
  helper.accessor("artists", {
    id: "step_artists",
    header: "Step artists",
    meta: { width: 9, isExtra: true, words: ({ artists }) => artists },
    cell: ({ getValue }) => <span className="block truncate">{getValue()}</span>,
  }),
]);

type PublicationSongsProps = {
  /** Page by page, as they came. */
  pages: PublicationSong[][];
  /** The pack that all of them are in. Not set for songs of many, which then say their pack. */
  publication?: Publication;
  /** The IDs of the columns whose site is off. */
  missing?: string[];
  /** The `order_by` of the list. */
  orderBy?: string | undefined;
  opened: OpenedSong;
  /** Gets more songs. Not set if there are none to get. */
  onMore?: (() => void) | undefined;
};

/** Songs of one pack or of many. */
export function PublicationSongs({ pages, publication, missing = [], orderBy, opened, onMore }: PublicationSongsProps) {
  const sources = pages.flat().flatMap((song) => {
    const source = sourceOf(song);
    return source === undefined ? [] : [{ source, path: song.path }];
  });
  usePreviewList(
    sources.map(({ source }) => ({ song: source, charts: [] })),
    {
      onFollow:
        opened.song === undefined
          ? undefined
          : (next) => opened.onSong(sources.find(({ source }) => source === next.song)?.path),
      onMore,
    },
  );
  const names = useNames();
  // One call for each page, so that the next page does not read all packs again.
  const packs = usePublicationsAt(publication ? [] : pages.map((songs) => songs.map(({ path }) => packOf(path))));
  const publicationOf = (song: PublicationSong) => publication ?? packs.find(({ path }) => path === packOf(song.path));
  const { table, layout, menu, measure } = useColumns({
    kind: "publication-songs",
    columns: COLUMNS,
    missing: publication ? ["publication", ...missing] : missing,
    rows: pages.flat().map((song) => ({
      song,
      publication: publicationOf(song),
      artists: song.stepArtists.map(names.artist).join(", "),
    })),
    getRowId: ({ song }) => song.path,
    actions: 8,
    orderBy,
  });
  return (
    <Table ref={measure} aria-label="Songs">
      <TableHeading table={table} layout={layout} menu={menu} />
      <tbody className="block">
        {table.getRowModel().rows.map((row) => {
          const { song, publication: pack } = row.original;
          return (
            <TableRow
              key={row.id}
              row={row}
              layout={layout}
              isOpen={row.id === opened.song}
              onPress={() => opened.onSong(row.id)}
              actions={
                <GetButton song={song} publication={pack} isInPack={publication !== undefined} onGet={opened.onGet} />
              }
            />
          );
        })}
      </tbody>
    </Table>
  );
}

function PackOf({ publication }: { publication: Publication | undefined }) {
  if (!publication) return null;
  const { displayName, path } = publication;
  return (
    <span className="relative line-clamp-2" title={displayName}>
      <PacksLink search={{ q: displayName, pack: path }}>{displayName}</PacksLink>
    </span>
  );
}

/** What to play of a song. What the library has asks no site. Not set if nobody can give it. */
export function sourceOf({ song, releasePreview }: PublicationSong): string | undefined {
  return song || releasePreview.replace(/\/preview$/, "") || undefined;
}

function PlayButton({ song }: { song: PublicationSong }) {
  const source = sourceOf(song);
  const { play, isPlaying } = usePlayButton(source === undefined ? undefined : { song: source });
  if (source === undefined) return <span className="size-9 shrink-0" />;
  return (
    <Button
      variant="ghost"
      size="icon"
      // Above the press of the row, which comes after it.
      className="relative z-10"
      aria-label={`${isPlaying ? "Pause" : "Play"} ${song.displayName}`}
      onClick={play}
    >
      {isPlaying ? <PauseIcon /> : <PlayIcon />}
    </Button>
  );
}
