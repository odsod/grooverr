import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { useInfiniteQuery } from "@connectrpc/connect-query";
import { createColumnHelper } from "@tanstack/react-table";

import { UNKNOWN } from "@/charts/format";
import { SectionHeading } from "@/components/list-section";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { dayText, packOf } from "@/discover/format";
import { GetButton, InLibrary } from "@/discover/get-button";
import { Listed } from "@/discover/listed";
import type { OpenedSong } from "@/discover/publication-songs";
import { ANYBODY } from "@/discover/search";
import { usePublicationsAt, usePublicationSong } from "@/discover/use-catalogue";
import { type IndexerPlay, IndexerPlaySchema } from "@/gen/api/grooverr/v1/indexer_play_pb";
import { IndexerPlayService } from "@/gen/api/grooverr/v1/indexer_play_service_pb";
import type { IndexerPlayer } from "@/gen/api/grooverr/v1/indexer_player_pb";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";

/** Small, because each row that can be got reads its song. */
const PAGE_SIZE = 20;

type PlayedLine = { play: IndexerPlay; player: string };

const helper = createColumnHelper<Features, PlayedLine>();

const scoreOf = ({ play }: PlayedLine) =>
  isFieldSet(play, IndexerPlaySchema.field.scorePercent) ? `${play.scorePercent.toFixed(2)} %` : "No result";
const dayOf = ({ play: { receiveTime } }: PlayedLine) => (receiveTime ? dayText(receiveTime) : "");

const COLUMNS = helper.columns([
  helper.accessor(({ play }) => String(play.level || UNKNOWN), {
    id: "level",
    header: "Level",
    enableHiding: false,
    meta: { width: 2 },
    cell: ({ getValue }) => <span className="block text-center font-display text-lg tabular-nums">{getValue()}</span>,
  }),
  helper.accessor(({ play }) => titleOf(play), {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: { width: 10, isName: true, words: ({ play }) => play.artist },
  }),
  helper.accessor(({ player }) => player, {
    id: "player",
    header: "Player",
    meta: { width: 8, words: ({ player }) => player },
    cell: ({ getValue }) => <span className="block truncate">{getValue()}</span>,
  }),
  helper.accessor(scoreOf, {
    id: "score_percent",
    header: "Score",
    meta: { width: 5, align: "right", words: scoreOf },
  }),
  helper.accessor(dayOf, {
    id: "receive_time",
    header: "Day",
    meta: { width: 6, align: "right", words: dayOf },
    cell: ({ row, getValue }) => {
      const { receiveTime } = row.original.play;
      return receiveTime && <time dateTime={timestampDate(receiveTime).toISOString()}>{getValue()}</time>;
    },
  }),
]);

type LastPlayedProps = {
  /** Those we watch. */
  players: IndexerPlayer[];
  opened: OpenedSong;
};

/** What those we watch played last: who, which song, how well and when. */
export function LastPlayed({ players, opened }: LastPlayedProps) {
  const plays = useInfiniteQuery(
    IndexerPlayService.method.listIndexerPlays,
    { parent: ANYBODY, maxPageSize: PAGE_SIZE, pageToken: "" },
    { pageParamKey: "pageToken", getNextPageParam: ({ nextPageToken }) => nextPageToken || undefined },
  );
  return (
    <Listed list={plays} empty="Nothing that they played is here yet.">
      <SectionHeading name="Played last" />
      <PlayedTable pages={plays.data?.pages.map(({ results }) => results) ?? []} players={players} opened={opened} />
    </Listed>
  );
}

function PlayedTable({ pages, players, opened }: LastPlayedProps & { pages: IndexerPlay[][] }) {
  const packs = usePublicationsAt(
    pages.map((plays) => plays.flatMap(({ publicationSong: song }) => (song ? [packOf(song)] : []))),
  );
  const { table, layout, menu, measure } = useColumns({
    kind: "indexer-plays",
    columns: COLUMNS,
    rows: pages.flat().map((play) => ({
      play,
      player: players.find(({ path }) => play.path.startsWith(`${path}/`))?.displayName ?? UNKNOWN,
    })),
    getRowId: ({ play }) => play.path,
    actions: 8,
  });
  return (
    <Table ref={measure} aria-label="Played last">
      <TableHeading table={table} layout={layout} menu={menu} />
      <tbody className="block" aria-label="Played last">
        {table.getRowModel().rows.map((row) => {
          const { play } = row.original;
          const { song, publicationSong } = play;
          return (
            <TableRow
              key={row.id}
              row={row}
              layout={layout}
              isOpen={publicationSong !== "" && publicationSong === opened.song}
              onPress={publicationSong ? () => opened.onSong(publicationSong) : undefined}
              actions={
                song ? (
                  <InLibrary name={titleOf(play)} pack={packOf(song)} song={song} />
                ) : (
                  publicationSong && (
                    <GetPlayed
                      song={publicationSong}
                      publication={packs.find(({ path }) => path === packOf(publicationSong))}
                      onGet={opened.onGet}
                    />
                  )
                )
              }
            />
          );
        })}
      </tbody>
    </Table>
  );
}

function titleOf({ displayName }: IndexerPlay): string {
  return displayName || "A song without a name";
}

type GetPlayedProps = { song: string; publication: Publication | undefined; onGet: OpenedSong["onGet"] };

function GetPlayed({ song: path, publication, onGet }: GetPlayedProps) {
  const { data: song } = usePublicationSong(path);
  return song && <GetButton song={song} publication={publication} onGet={onGet} />;
}
