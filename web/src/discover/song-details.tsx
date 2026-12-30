import { isFieldSet } from "@bufbuild/protobuf";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { ExternalLinkIcon, PauseIcon, PlayIcon, XIcon } from "lucide-react";
import type { ReactNode } from "react";

import { bpmText, lengthText } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { packOf, siteOf } from "@/discover/format";
import { GetButton } from "@/discover/get-button";
import { StepArtistLinks } from "@/discover/publication-facts";
import { usePublication, usePublicationSong, useRelease, useSiteNames } from "@/discover/use-catalogue";
import type { Wanted } from "@/discover/use-downloads";
import { PublicationSongSchema } from "@/gen/api/grooverr/v1/publication_song_pb";
import type { Release_Steps } from "@/gen/api/grooverr/v1/release_pb";
import { usePlay } from "@/preview/use-play";
import { shortcuts } from "@/shortcuts";
import { usePlayStyle } from "@/songs/play-style";

type SongDetailsProps = { path: string; onGet: (wanted: Wanted) => void; onClose: () => void };

/** A song that a site has: what is known about it, and how to get only this one. */
export function SongDetails({ path, onGet, onClose }: SongDetailsProps) {
  const { data: song, error } = usePublicationSong(path);
  const { data: publication } = usePublication(packOf(path));
  // The page of the song on the first site, which can also say more about its steps.
  const { data: release } = useRelease(song?.releases[0]);
  const nameOf = useSiteNames();
  // What the library has asks no site.
  const source = song?.song || song?.releasePreview.replace(/\/preview$/, "") || undefined;
  const { play, isPlaying } = usePlay(source === undefined ? undefined : { song: source });
  useHotkeys([
    { hotkey: shortcuts.preview, callback: play },
    { hotkey: shortcuts.close, callback: onClose },
  ]);
  const { lengthSeconds, minBpm } = PublicationSongSchema.field;
  const facts: [string, ReactNode][] = song
    ? [
        ["Pack", publication?.displayName],
        ["Sites", song.releases.map((each) => nameOf(siteOf(each))).join(", ")],
        ["BPM", isFieldSet(song, minBpm) && bpmText(song)],
        ["Length", isFieldSet(song, lengthSeconds) && lengthText(song.lengthSeconds)],
        ["Steps by", song.stepArtists.length > 0 ? <StepArtistLinks paths={song.stepArtists} /> : release?.credit],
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
          <Levels steps={song.steps.length > 0 ? song.steps : (release?.steps ?? [])} />
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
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

/** Each level of the chosen style. */
function Levels({ steps }: { steps: Release_Steps[] }) {
  const { name, stepsType } = usePlayStyle();
  const own = steps.filter((each) => each.stepsType === stepsType).toSorted((a, b) => a.level - b.level);
  if (steps.length === 0) return null;
  if (own.length === 0) return <p className="text-muted-foreground">No {name.toLowerCase()}</p>;
  return (
    <ul aria-label="Levels" className="flex flex-wrap gap-y-1">
      {own.map(({ difficulty, level }, index) => (
        // A song can have many edits.
        <li key={index}>
          <LevelChip difficulty={difficulty} level={level} />
        </li>
      ))}
    </ul>
  );
}
