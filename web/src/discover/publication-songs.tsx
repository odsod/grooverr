import { isFieldSet } from "@bufbuild/protobuf";
import { cn } from "cn";

import { LARGEST_PAGE } from "@/api/all-pages";
import { lengthText } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import { ErrorNotice } from "@/components/notice";
import { packOf, siteOf } from "@/discover/format";
import { GetButton } from "@/discover/get-button";
import { entryIn, scoreText } from "@/discover/popularity";
import { OPEN, type Opened, ROW, ShowMore, Waiting } from "@/discover/publication-list";
import { SiteBadge } from "@/discover/site-badge";
import { Unreachable } from "@/discover/unreachable";
import { ANY_PACK, usePublicationsOf, usePublicationSongs, useSiteNames } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import { type PublicationSong, PublicationSongSchema } from "@/gen/api/grooverr/v1/publication_song_pb";
import { usePlayStyle } from "@/songs/play-style";

export type OpenedSong = Pick<Opened, "song" | "onSong" | "onGet">;

type PublicationSongsProps = {
  /** The pack that all of them are in. Not set for songs of many, which then say their pack. */
  publication?: Publication;
  /** Which songs, as the `filter` of ListPublicationSongs. */
  filter?: string;
  /** The ranking whose number shows. */
  ranking?: string;
  /** Shows only so many, without a way to more. */
  only?: number;
  /** What it says if there is none. */
  empty: string;
  opened: OpenedSong;
};

/** Songs of one pack or of many. Like `PublicationList`, it asks for them itself. */
export function PublicationSongs({ publication, filter, ranking, only, empty, opened }: PublicationSongsProps) {
  // An opened pack shows all of its songs.
  const list = usePublicationSongs(publication?.path ?? ANY_PACK, filter, publication && LARGEST_PAGE);
  if (list.error) return <ErrorNotice error={list.error} />;
  if (!list.data) return <Waiting />;
  const { pages } = list.data;
  const unreachable = pages[0]?.unreachable ?? [];
  return (
    <>
      {unreachable.length > 0 && (
        <div className="border-b p-3">
          <Unreachable sites={unreachable} />
        </div>
      )}
      {pages[0]?.results.length === 0 && <p className="border-b p-3 text-muted-foreground">{empty}</p>}
      <ul aria-label="Songs" className="@container">
        {pages.map(({ results, nextPageToken }) => (
          <SongPage
            key={nextPageToken}
            songs={results.slice(0, only)}
            publication={publication}
            ranking={ranking}
            opened={opened}
          />
        ))}
      </ul>
      {only === undefined && list.hasNextPage && (
        <ShowMore isBusy={list.isFetchingNextPage} onMore={() => void list.fetchNextPage()} />
      )}
    </>
  );
}

type SongPageProps = {
  songs: PublicationSong[];
  publication: Publication | undefined;
  ranking: string | undefined;
  opened: OpenedSong;
};

/** One page of songs, which reads the packs of all of them at once. */
function SongPage({ songs, publication, ranking, opened }: SongPageProps) {
  const packs = usePublicationsOf(publication ? [] : songs);
  return songs.map((song) => {
    const pack = publication ?? packs.find(({ path }) => path === packOf(song.path));
    const entry = entryIn(ranking, song);
    const score = entry && entry.score > 0 && `score ${scoreText(entry.score)}`;
    const about = [song.artist, !publication && pack?.displayName, score];
    return (
      <SongLine
        key={song.path}
        song={song}
        opened={opened}
        publication={pack}
        about={about}
        withSites={publication === undefined}
      />
    );
  });
}

type SongLineProps = {
  song: PublicationSong;
  opened: OpenedSong;
  publication: Publication | undefined;
  about: (string | false | undefined)[];
  withSites: boolean;
};

function SongLine({ song, opened, publication, about, withSites }: SongLineProps) {
  const nameOf = useSiteNames();
  const { stepsType } = usePlayStyle();
  const levels = song.steps.filter((each) => each.stepsType === stepsType).toSorted((a, b) => a.level - b.level);
  return (
    <li className={ROW}>
      <button
        type="button"
        aria-current={song.path === opened.song}
        onClick={() => opened.onSong(song.path)}
        className={cn(OPEN, "flex-1")}
      >
        <span className="block truncate font-medium">{song.displayName}</span>
        <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
          {withSites && song.releases.map((each) => <SiteBadge key={each} name={nameOf(siteOf(each))} />)}
          <span className="truncate">{about.filter(Boolean).join(" · ")}</span>
        </span>
      </button>
      {isFieldSet(song, PublicationSongSchema.field.lengthSeconds) && (
        <span className="hidden text-muted-foreground tabular-nums @2xl:block">{lengthText(song.lengthSeconds)}</span>
      )}
      <span className="hidden pl-2 @2xl:flex">
        {levels.map(({ difficulty, level }, index) => (
          // A song can have many edits.
          <LevelChip key={index} difficulty={difficulty} level={level} className="-ml-2 w-12 text-base" />
        ))}
      </span>
      <span className="relative">
        <GetButton song={song} publication={publication} onGet={opened.onGet} />
      </span>
    </li>
  );
}
