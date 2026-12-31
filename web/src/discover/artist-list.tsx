import { isFieldSet } from "@bufbuild/protobuf";

import { counted } from "@/components/counted";
import { Tag } from "@/components/pack-row";
import { dayText, scoreText } from "@/discover/format";
import { COLUMNS, Headings, LinkRow, PackNumbers } from "@/discover/link-row";
import { type StepArtist, StepArtistSchema } from "@/gen/api/grooverr/v1/step_artist_pb";

const TAGS = "hidden min-w-0 flex-1 gap-1.5 overflow-hidden @3xl:flex";
const NEWEST = "hidden w-24 shrink-0 text-right tabular-nums @5xl:block";

/** Most have only a few, and the others say little. */
const MOST_TAGS = 5;

type ArtistListProps = {
  artists: StepArtist[];
  /** The score of itgcontent.net shows in the place of the plays: they are sorted by it, or nobody counts the plays. */
  hasScores: boolean;
  /** Also their other names, which say why the words found them. */
  hasAliases: boolean;
};

export function ArtistList({ artists, hasScores, hasAliases }: ArtistListProps) {
  return (
    <div className="@container">
      <Headings name="Step artist">
        <span className={TAGS}>Tags of their packs</span>
        <span className={COLUMNS.number}>Packs</span>
        <span className={COLUMNS.number}>In library</span>
        <span className={COLUMNS.ofSite}>{hasScores ? "itgcontent.net score" : "Plays of their packs"}</span>
        <span className={NEWEST}>Newest pack</span>
      </Headings>
      <ul aria-label="Step artists">
        {artists.map((artist) => (
          <ArtistRow key={artist.path} artist={artist} hasScores={hasScores} hasAliases={hasAliases} />
        ))}
      </ul>
    </div>
  );
}

type ArtistRowProps = Omit<ArtistListProps, "artists"> & { artist: StepArtist };

function ArtistRow({ artist, hasScores, hasAliases }: ArtistRowProps) {
  const { path, displayName, knownAliases, tags, publicationCount } = artist;
  const newest = artist.latestPublishTime && dayText(artist.latestPublishTime);
  const { itgcontentScore, arrowcloudWeeklyPlayCount } = StepArtistSchema.field;
  const [field, value] = hasScores
    ? [itgcontentScore, artist.itgcontentScore]
    : [arrowcloudWeeklyPlayCount, artist.arrowcloudWeeklyPlayCount];
  const number = isFieldSet(artist, field) ? value : undefined;
  const numberText = number && (hasScores ? `score ${scoreText(number)}` : counted(number, "play"));
  return (
    <LinkRow
      name={displayName}
      about={hasAliases && knownAliases.length > 0 && `also ${knownAliases.join(", ")}`}
      search={{ artist: path }}
      narrow={[counted(publicationCount, "pack"), numberText, newest].filter(Boolean).join(" · ")}
    >
      <span className={TAGS}>
        {tags.slice(0, MOST_TAGS).map((tag) => (
          <Tag key={tag}>{tag}</Tag>
        ))}
      </span>
      <PackNumbers of={artist} number={number} />
      <span className={NEWEST}>{newest}</span>
    </LinkRow>
  );
}
