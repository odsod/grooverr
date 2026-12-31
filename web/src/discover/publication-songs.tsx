import { isFieldSet } from "@bufbuild/protobuf";
import { cn } from "cn";
import { PauseIcon, PlayIcon } from "lucide-react";

import { bpmText } from "@/charts/format";
import { PacksLink } from "@/components/pack-row";
import { OPEN, ROW } from "@/components/row";
import { Button } from "@/components/ui/button";
import { packOf, scoreText } from "@/discover/format";
import { GetButton } from "@/discover/get-button";
import type { Opened } from "@/discover/publication-list";
import { scoreName } from "@/discover/search";
import { SongLevels } from "@/discover/song-levels";
import { usePublicationsOf } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import { type PublicationSong, PublicationSongSchema } from "@/gen/api/grooverr/v1/publication_song_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";
import { usePlayButton } from "@/preview/use-play";

export type OpenedSong = Pick<Opened, "song" | "onSong" | "onGet">;

type PublicationSongsProps = {
  /** Page by page, as they came. */
  pages: PublicationSong[][];
  /** The pack that all of them are in. Not set for songs of many, which then say their pack. */
  publication?: Publication;
  /** The top list whose number shows. */
  ranking?: Ranking | undefined;
  opened: OpenedSong;
};

/** The columns of a wide list. A narrow row has the pack and the levels below the title. */
const PACK = "relative hidden w-44 shrink-0 @4xl:block";
const LEVELS = "order-last basis-full @4xl:order-none @4xl:w-56 @4xl:shrink-0 @4xl:basis-auto";
const TEMPO = "hidden w-16 shrink-0 text-right tabular-nums @5xl:block";
const SCORE = "hidden w-20 shrink-0 text-right tabular-nums @4xl:block";

/** Songs of one pack or of many. */
export function PublicationSongs({ pages, publication, ranking, opened }: PublicationSongsProps) {
  return (
    <div className="@container">
      <div aria-hidden className="hidden h-7 items-center gap-3 border-b px-3 text-xs text-muted-foreground @4xl:flex">
        <span className="w-9" />
        <span className="flex-1">Title</span>
        {!publication && <span className={PACK}>Pack</span>}
        <span className={LEVELS}>Levels</span>
        <span className={TEMPO}>BPM</span>
        {ranking && <span className={SCORE}>{scoreName(ranking)}</span>}
        <span className="w-32" />
      </div>
      <ul aria-label="Songs">
        {pages.map((songs, index) => (
          <SongPage key={index} songs={songs} publication={publication} ranking={ranking} opened={opened} />
        ))}
      </ul>
    </div>
  );
}

type SongPageProps = {
  songs: PublicationSong[];
  publication: Publication | undefined;
  ranking: Ranking | undefined;
  opened: OpenedSong;
};

/** One page of songs, which reads the packs of all of them at once. */
function SongPage({ songs, publication, ranking, opened }: SongPageProps) {
  const packs = usePublicationsOf(publication ? [] : songs);
  return songs.map((song) => (
    <SongLine
      key={song.path}
      song={song}
      publication={publication ?? packs.find(({ path }) => path === packOf(song.path))}
      withPack={publication === undefined}
      ranking={ranking}
      opened={opened}
    />
  ));
}

type SongLineProps = {
  song: PublicationSong;
  /** Not set while it is read. */
  publication: Publication | undefined;
  withPack: boolean;
  ranking: Ranking | undefined;
  opened: OpenedSong;
};

function SongLine({ song, publication, withPack, ranking, opened }: SongLineProps) {
  const entry = song.rankingEntries.find(({ path }) => path.startsWith(`${ranking?.path}/entries/`));
  const pack = publication && (
    <span className="line-clamp-2" title={publication.displayName}>
      <PacksLink search={{ q: publication.displayName, pack: publication.path }}>{publication.displayName}</PacksLink>
    </span>
  );
  return (
    <li className={cn(ROW, "flex-wrap @4xl:flex-nowrap")}>
      <PlayButton song={song} />
      <div className="min-w-36 flex-1">
        <button
          type="button"
          aria-current={song.path === opened.song}
          onClick={() => opened.onSong(song.path)}
          className={cn(OPEN, "block w-full")}
        >
          <span className="block truncate font-medium">{song.displayName}</span>
          <span className="block truncate text-xs text-muted-foreground">{song.artist}</span>
        </button>
        {withPack && <span className="relative text-xs @4xl:hidden">{pack}</span>}
      </div>
      {withPack && <span className={PACK}>{pack}</span>}
      <span className={LEVELS}>
        <SongLevels song={song} />
      </span>
      <span className={TEMPO}>{isFieldSet(song, PublicationSongSchema.field.minBpm) && bpmText(song)}</span>
      {ranking && <span className={SCORE}>{entry && entry.score > 0 && scoreText(entry.score)}</span>}
      <span className="relative">
        <GetButton song={song} publication={publication} isInPack={!withPack} onGet={opened.onGet} />
      </span>
    </li>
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
