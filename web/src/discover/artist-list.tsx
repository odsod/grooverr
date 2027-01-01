import { isFieldSet } from "@bufbuild/protobuf";
import { createColumnHelper } from "@tanstack/react-table";

import { counted } from "@/components/counted";
import { Tag } from "@/components/pack-row";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { dayText, scoreText } from "@/discover/format";
import { packCounts } from "@/discover/pack-counts";
import { type StepArtist, StepArtistSchema } from "@/gen/api/grooverr/v1/step_artist_pb";

/** Most have only a few, and the others say little. */
const MOST_TAGS = 5;

type ArtistLine = { artist: StepArtist; hasAliases: boolean };

const helper = createColumnHelper<Features, ArtistLine>();

const newestOf = ({ artist: { latestPublishTime } }: ArtistLine) =>
  latestPublishTime ? dayText(latestPublishTime) : "";
const { itgcontentScore, arrowcloudWeeklyPlayCount } = StepArtistSchema.field;
const playsOf = ({ artist }: ArtistLine) =>
  isFieldSet(artist, arrowcloudWeeklyPlayCount) ? artist.arrowcloudWeeklyPlayCount : undefined;
const scoreOf = ({ artist }: ArtistLine) =>
  isFieldSet(artist, itgcontentScore) ? scoreText(artist.itgcontentScore) : "";

const COLUMNS = helper.columns([
  helper.accessor(({ artist }) => artist.displayName, {
    id: "display_name",
    header: "Step artist",
    enableHiding: false,
    meta: {
      width: 12,
      isName: true,
      words: ({ hasAliases, artist: { knownAliases } }) =>
        hasAliases && knownAliases.length > 0 ? `also ${knownAliases.join(", ")}` : "",
    },
  }),
  ...packCounts(({ artist }: ArtistLine) => artist),
  helper.accessor((line) => playsOf(line)?.toLocaleString("en") ?? "", {
    id: "arrowcloud_weekly_play_count",
    header: "Plays of their packs",
    meta: {
      width: 8,
      align: "right",
      words: (line) => {
        const plays = playsOf(line);
        return plays ? counted(plays, "play") : "";
      },
    },
  }),
  helper.accessor(newestOf, {
    id: "latest_publish_time",
    header: "Newest pack",
    meta: { width: 6, align: "right", words: newestOf },
  }),
  helper.accessor(({ artist: { tags } }) => tags.join(", "), {
    id: "tags",
    header: "Tags of their packs",
    meta: { width: 18, words: ({ artist: { tags } }) => tags.slice(0, MOST_TAGS).join(", ") },
    cell: ({ row }) => (
      <span className="flex gap-1.5 overflow-hidden">
        {row.original.artist.tags.slice(0, MOST_TAGS).map((tag) => (
          <Tag key={tag}>{tag}</Tag>
        ))}
      </span>
    ),
  }),
  helper.accessor(scoreOf, {
    id: "itgcontent_score",
    header: "itgcontent.net score",
    meta: {
      width: 8,
      align: "right",
      isExtra: true,
      words: (line) => (scoreOf(line) ? `score ${scoreOf(line)}` : ""),
    },
  }),
]);

type ArtistListProps = {
  artists: StepArtist[];
  /** Also their other names, which say why the words found them. */
  hasAliases: boolean;
  /** The IDs of the columns whose site is off. */
  missing: string[];
  /** The `order_by` of the list. */
  orderBy: string | undefined;
};

export function ArtistList({ artists, hasAliases, missing, orderBy }: ArtistListProps) {
  const { table, layout, menu, measure } = useColumns({
    kind: "step-artists",
    columns: COLUMNS,
    missing,
    rows: artists.map((artist) => ({ artist, hasAliases })),
    getRowId: ({ artist }) => artist.path,
    actions: 0,
    orderBy,
  });
  return (
    <Table ref={measure} aria-label="Step artists">
      <TableHeading table={table} layout={layout} menu={menu} />
      <tbody className="block">
        {table.getRowModel().rows.map((row) => (
          <TableRow key={row.id} row={row} layout={layout} link={{ artist: row.id }} />
        ))}
      </tbody>
    </Table>
  );
}
