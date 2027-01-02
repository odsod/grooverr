import { Link } from "@tanstack/react-router";
import { CheckIcon, ChevronDownIcon, DownloadIcon, ExternalLinkIcon } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { DownloadProgress } from "@/discover/download-progress";
import { packOf, siteOf } from "@/discover/format";
import { useRelease, useSiteNames } from "@/discover/use-catalogue";
import { downloadOf, type PackOrSong, useDownloads, type Wanted } from "@/discover/use-downloads";
import { Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { AddManyButton } from "@/playlists/add-many";
import { useCanGet, useTakesNoDownloads } from "@/playlists/use-can-change";

type GetButtonProps = PackOrSong & {
  onGet: (wanted: Wanted) => void;
  /** The library has only some songs of the pack. */
  isIncomplete?: boolean;
  /** A song in its opened pack, which has its own button. */
  isInPack?: boolean;
};

/**
 * One press gets the pack from the first site, also for a song, because most people want whole packs. The rest of a
 * pack comes from where its first songs came. The menu has the other ways, each for one time. Then the button is the progress, and then the way to it (ADR-0033).
 */
export function GetButton({ onGet, isIncomplete = false, isInPack = false, ...wanted }: GetButtonProps) {
  const { data: downloads = [] } = useDownloads();
  const nameOf = useSiteNames();
  const canGet = useCanGet();
  const takesNone = useTakesNoDownloads();
  const { song, publication } = wanted;
  const name = (song ?? publication)?.displayName ?? "";
  // The library can have the pack of a song, and not the song.
  const pack = song ? packOf(song.song) : publication.pack;
  const releases = publication?.releases ?? [];
  // Not set if no site offers this song by itself.
  const onlySong = song?.releases.find((release) => !releases.includes(release));
  const same = releases.find((release) => isIncomplete && release === publication?.packRelease);
  // The rest of a pack goes to where the pack is.
  const get = (release: string) => onGet({ release, pack });
  const first = isInPack ? onlySong : (same ?? releases[0]);
  const download = downloadOf(downloads, wanted);
  const isDone = download?.state === Download_State.SUCCEEDED;
  if (pack !== "" && !isIncomplete) return <InLibrary name={name} pack={pack} song={song?.song} />;
  if (download && !isDone) {
    // Another site can have the whole pack too.
    const others = [...(song?.releases ?? []), ...releases];
    return <DownloadProgress download={download} releases={[...new Set(others)]} onGet={get} />;
  }
  // One that is done, and whose pack is gone again, can come a second time.
  if (isDone && !isIncomplete && download.packs[0] !== undefined)
    return <InLibrary name={name} pack={download.packs[0]} song={song && download.song} />;
  // The pack of a song is read after the song.
  if (first === undefined) return <span className="inline-block w-32" />;
  if (takesNone) return <OnSite name={name} release={first} />;
  const hasMenu = !isInPack && (releases.length > 1 || onlySong !== undefined);
  return (
    <span className="inline-flex shrink-0">
      <Button
        variant="outline"
        className={hasMenu ? "w-23 rounded-r-none px-2" : "w-32 px-2"}
        aria-label={
          song && !isInPack ? `Get the pack of ${name}` : isIncomplete ? `Get all songs of ${name}` : `Get ${name}`
        }
        disabled={!canGet}
        onClick={() => get(first)}
      >
        {!song && <DownloadIcon />}
        {isInPack ? "Get song" : song ? "Get pack" : isIncomplete ? "Get all" : "Get"}
      </Button>
      {hasMenu && (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="outline"
              size="icon"
              className="-ml-px rounded-l-none"
              aria-label={`Other ways to get ${name}`}
              disabled={!canGet}
            >
              <ChevronDownIcon />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {onlySong !== undefined && (
              <DropdownMenuItem onSelect={() => get(onlySong)}>Only this song</DropdownMenuItem>
            )}
            {releases
              .filter((release) => release !== first)
              .map((release) => (
                <DropdownMenuItem key={release} onSelect={() => get(release)}>
                  Get {song && "the pack "}from {nameOf(siteOf(release))}
                </DropdownMenuItem>
              ))}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </span>
  );
}

/** The page of the site, where a person gets it themselves. */
function OnSite({ name, release: path }: { name: string; release: string }) {
  const { data: release } = useRelease(path);
  const site = useSiteNames()(siteOf(path));
  if (!release?.pageUrl) return <span className="inline-block w-32" />;
  return (
    <Button asChild variant="outline" className="w-32 px-2">
      <a href={release.pageUrl} target="_blank" rel="noreferrer" aria-label={`${name} on ${site}`}>
        <ExternalLinkIcon />
        <span className="truncate">{site}</span>
      </a>
    </Button>
  );
}

type InLibraryProps = {
  name: string;
  pack: string;
  /** Not set for a pack, and empty if nobody knows which song of the pack it is. */
  song: string | undefined;
};

/** The way to what the library has, and to put it on a playlist at once. */
export function InLibrary({ name, pack, song }: InLibraryProps) {
  return (
    <span className="inline-flex w-32 shrink-0 justify-end">
      <Button asChild variant="ghost" className="flex-1 px-1 text-muted-foreground">
        <Link to="/library" search={{ pack }} aria-label={`${name} is in the library`}>
          <CheckIcon />
          In library
        </Link>
      </Button>
      {song !== "" && <AddManyButton name={name} pack={pack} {...(song !== undefined && { song })} />}
    </span>
  );
}
