import { isFieldSet } from "@bufbuild/protobuf";

import { counted } from "@/components/counted";
import { Tag } from "@/components/pack-row";
import { dayText } from "@/discover/format";
import { COLUMNS, Headings, LinkRow, PackNumbers } from "@/discover/link-row";
import { type StepArtist, StepArtistSchema } from "@/gen/api/grooverr/v1/step_artist_pb";

const TAGS = "hidden min-w-0 flex-1 gap-1.5 overflow-hidden @3xl:flex";
const NEWEST = "hidden w-24 shrink-0 text-right tabular-nums @5xl:block";

/** Most have only a few, and the others say little. */
const MOST_TAGS = 5;

type ArtistListProps = {
  artists: StepArtist[];
  /** They are in the order of a top list, from its first place. */
  hasPlaces: boolean;
  /** Also their other names, which say why the words found them. */
  hasAliases: boolean;
};

export function ArtistList({ artists, hasPlaces, hasAliases }: ArtistListProps) {
  return (
    <div className="@container">
      <Headings name="Step artist" hasPlaces={hasPlaces}>
        <span className={TAGS}>Tags of their packs</span>
        <span className={COLUMNS.number}>Packs</span>
        <span className={COLUMNS.number}>In library</span>
        <span className={COLUMNS.plays}>Plays of their packs</span>
        <span className={NEWEST}>Newest pack</span>
      </Headings>
      <ul aria-label="Step artists">
        {artists.map((artist, index) => (
          <ArtistRow
            key={artist.path}
            artist={artist}
            place={hasPlaces ? index + 1 : undefined}
            hasAliases={hasAliases}
          />
        ))}
      </ul>
    </div>
  );
}

type ArtistRowProps = { artist: StepArtist; place: number | undefined; hasAliases: boolean };

function ArtistRow({ artist, place, hasAliases }: ArtistRowProps) {
  const { path, displayName, knownAliases, tags, publicationCount, publicationWeeklyPlayCount } = artist;
  const newest = artist.latestPublishTime && dayText(artist.latestPublishTime);
  const plays = publicationWeeklyPlayCount > 0 && counted(publicationWeeklyPlayCount, "play");
  return (
    <LinkRow
      name={displayName}
      about={hasAliases && knownAliases.length > 0 && `also ${knownAliases.join(", ")}`}
      search={{ artist: path }}
      place={place}
      narrow={[counted(publicationCount, "pack"), plays, newest].filter(Boolean).join(" · ")}
    >
      <span className={TAGS}>
        {tags.slice(0, MOST_TAGS).map((tag) => (
          <Tag key={tag}>{tag}</Tag>
        ))}
      </span>
      <PackNumbers of={artist} hasPlays={isFieldSet(artist, StepArtistSchema.field.publicationWeeklyPlayCount)} />
      <span className={NEWEST}>{newest}</span>
    </LinkRow>
  );
}
