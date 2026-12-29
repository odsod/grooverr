import { timestampDate } from "@bufbuild/protobuf/wkt";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { ExternalLinkIcon, PauseIcon, PlayIcon, XIcon } from "lucide-react";

import { bpmText, lengthText } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { GetButton } from "@/discover/get-button";
import { ofRelease, siteOf } from "@/discover/offer";
import type { Wanted } from "@/discover/use-downloads";
import { useRelease, useSiteNames } from "@/discover/use-releases";
import type { Release } from "@/gen/api/grooverr/v1/release_pb";
import { usePlay } from "@/preview/use-play";
import { shortcuts } from "@/shortcuts";
import { usePlayStyle } from "@/songs/play-style";

type ReleaseDetailsProps = { path: string; onGet: (wanted: Wanted) => void; onClose: () => void };

/** A song that a site has: what is known about it, and how to get only this one. */
export function ReleaseDetails({ path, onGet, onClose }: ReleaseDetailsProps) {
  const { data: release, error } = useRelease(path);
  const nameOf = useSiteNames();
  // What the library has asks no site.
  const source = release?.song || (release?.hasPreview ? path : undefined);
  const { play, isPlaying } = usePlay(source === undefined ? undefined : { song: source });
  useHotkeys([
    { hotkey: shortcuts.preview, callback: play },
    { hotkey: shortcuts.close, callback: onClose },
  ]);
  return (
    <section
      aria-label={release?.displayName ?? "Song"}
      className="grid gap-3 rounded-lg border bg-card p-3 text-card-foreground"
    >
      <div className="flex items-start gap-1">
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-xl wrap-anywhere">{release?.displayName}</h2>
          <p className="text-muted-foreground">{release?.artist}</p>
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
      {!release && !error && <Loading />}
      {release && (
        <>
          <div className="flex flex-wrap gap-2">
            <GetButton offer={ofRelease(release)} onGet={onGet} />
            {release.pageUrl !== "" && (
              <Button asChild variant="ghost">
                <a href={release.pageUrl} target="_blank" rel="noreferrer">
                  <ExternalLinkIcon />
                  Page
                </a>
              </Button>
            )}
          </div>
          <Levels release={release} />
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
            {factsOf(release, nameOf(siteOf(path))).map(([name, value]) => (
              <div key={name} className="contents">
                <dt className="text-muted-foreground">{name}</dt>
                <dd className="text-right wrap-anywhere tabular-nums">{value}</dd>
              </div>
            ))}
          </dl>
        </>
      )}
    </section>
  );
}

/** Each level of the chosen style, or from the lowest to the highest if the site says no more. */
function Levels({ release: { steps, minLevel, maxLevel } }: { release: Release }) {
  const { name, stepsType } = usePlayStyle();
  const own = steps.filter((each) => each.stepsType === stepsType).toSorted((a, b) => a.level - b.level);
  if (steps.length === 0) {
    if (maxLevel === 0) return null;
    return <p>{minLevel === maxLevel ? `Level ${maxLevel}` : `Levels ${minLevel} to ${maxLevel}`}</p>;
  }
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

function factsOf(release: Release, site: string): [string, string][] {
  const { packDisplayName, maxBpm, lengthSeconds, credit, publishTime } = release;
  const facts: [string, string | false | undefined][] = [
    ["Pack", packDisplayName],
    ["Site", site],
    ["BPM", maxBpm > 0 && bpmText(release)],
    ["Length", lengthSeconds > 0 && lengthText(release.lengthSeconds)],
    ["Steps by", credit],
    ["On the site since", publishTime && timestampDate(publishTime).toLocaleDateString("sv")],
  ];
  return facts.flatMap(([name, value]) => (value ? [[name, value]] : []));
}
