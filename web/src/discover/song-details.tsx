import { isFieldSet } from "@bufbuild/protobuf";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { cn } from "cn";
import { ExternalLinkIcon, PauseIcon, PlayIcon, XIcon } from "lucide-react";
import { Fragment, type ReactNode, useState } from "react";

import { bpmText, lengthText } from "@/charts/format";
import { MoreButton } from "@/components/more-button";
import { ErrorNotice } from "@/components/notice";
import { PacksLink, StepArtistLinks } from "@/components/pack-row";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { packOf, siteOf } from "@/discover/format";
import { GetButton } from "@/discover/get-button";
import { sourceOf } from "@/discover/publication-songs";
import { SongLevels } from "@/discover/song-levels";
import { usePublication, usePublicationsAt, usePublicationSong, useNames, useRelease } from "@/discover/use-catalogue";
import type { Wanted } from "@/discover/use-downloads";
import { PublicationSongSchema } from "@/gen/api/grooverr/v1/publication_song_pb";
import { usePlay } from "@/preview/use-play";
import { shortcuts } from "@/shortcuts";

type SongDetailsProps = { path: string; onGet: (wanted: Wanted) => void; onClose: () => void };

/** A song that a site has: what is known about it, and how to get it. */
export function SongDetails({ path, onGet, onClose }: SongDetailsProps) {
  // It stays when a person goes through the songs.
  const [isWhole, setIsWhole] = useState(false);
  const { data: song, error } = usePublicationSong(path);
  const { data: publication } = usePublication(packOf(path));
  const others = usePublicationsAt([song?.otherPublications ?? []]);
  // The page of the song on the first site, which can also say more about its steps.
  const { data: release } = useRelease(song?.releases[0]);
  const names = useNames();
  const source = song && sourceOf(song);
  const { play, isPlaying } = usePlay(source === undefined ? undefined : { song: source });
  useHotkeys([
    { hotkey: shortcuts.preview, callback: play },
    { hotkey: shortcuts.close, callback: onClose },
  ]);
  const { lengthSeconds, minBpm, arrowcloudWeeklyPlayCount } = PublicationSongSchema.field;
  const facts: [string, ReactNode][] = song
    ? [
        ["Pack", publication?.displayName],
        [
          "Also in",
          others.length > 0 &&
            others.map((other, index) => (
              <Fragment key={other.path}>
                {index > 0 && ", "}
                <PacksLink search={{ q: other.displayName, pack: other.path }}>{other.displayName}</PacksLink>
              </Fragment>
            )),
        ],
        [
          "Passed this week",
          isFieldSet(song, arrowcloudWeeklyPlayCount) && song.arrowcloudWeeklyPlayCount.toLocaleString("en"),
        ],
        ["Sites", song.releases.map((each) => names.site(siteOf(each))).join(", ")],
        ["BPM", isFieldSet(song, minBpm) && bpmText(song)],
        ["Length", isFieldSet(song, lengthSeconds) && lengthText(song.lengthSeconds)],
        [
          "Steps by",
          song.stepArtists.length > 0 ? (
            <StepArtistLinks
              stepArtists={song.stepArtists.map((artist) => ({ path: artist, name: names.artist(artist) }))}
            />
          ) : (
            release?.credit
          ),
        ],
      ]
    : [];
  return (
    <section
      aria-label={song?.displayName ?? "Song"}
      className="grid gap-3 rounded-lg border bg-card p-3 text-card-foreground"
    >
      <div className="flex items-start gap-1">
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-xl wrap-anywhere">{song?.displayName}</h2>
          <p className="text-muted-foreground">{song?.artist}</p>
        </div>
        {source !== undefined && (
          <Button size="icon" aria-label={isPlaying ? "Pause this song" : "Play this song"} onClick={play}>
            {isPlaying ? <PauseIcon /> : <PlayIcon />}
          </Button>
        )}
        <Button variant="ghost" size="icon" aria-label="Close the song" onClick={onClose}>
          <XIcon />
        </Button>
      </div>
      {error && <ErrorNotice error={error} />}
      {!song && !error && <Loading />}
      {song && (
        <>
          <div className="flex flex-wrap gap-2">
            <GetButton song={song} publication={publication} onGet={onGet} />
            {release && release.pageUrl !== "" && (
              <Button asChild variant="ghost">
                <a href={release.pageUrl} target="_blank" rel="noreferrer">
                  <ExternalLinkIcon />
                  Page
                </a>
              </Button>
            )}
          </div>
          <div className="flex items-start gap-1">
            <div className="flex-1">
              <SongLevels song={song} steps={release?.steps.length ? release.steps : song.steps} />
            </div>
            <MoreButton isWhole={isWhole} onWhole={setIsWhole} />
          </div>
          <dl className={cn("grid grid-cols-[auto_1fr] gap-x-4 gap-y-1", !isWhole && "max-md:hidden")}>
            {facts.map(
              ([name, value]) =>
                value && (
                  <div key={name} className="contents">
                    <dt className="text-muted-foreground">{name}</dt>
                    <dd className="text-right wrap-anywhere tabular-nums">{value}</dd>
                  </div>
                ),
            )}
          </dl>
        </>
      )}
    </section>
  );
}
