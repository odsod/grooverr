import { Link } from "@tanstack/react-router";
import { CheckIcon, ChevronDownIcon, DownloadIcon } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { DownloadProgress } from "@/discover/download-progress";
import { packOf, siteOf } from "@/discover/format";
import { useSiteNames } from "@/discover/use-catalogue";
import { downloadOf, type PackOrSong, useDownloads, type Wanted } from "@/discover/use-downloads";
import { Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { AddManyButton } from "@/playlists/add-many";
import { useCanChange } from "@/playlists/use-can-change";

type GetButtonProps = PackOrSong & { onGet: (wanted: Wanted) => void };

/** One press gets it from the default site. Then the button is the progress, and then the way to it (ADR-0033). */
export function GetButton({ onGet, ...wanted }: GetButtonProps) {
  const { data: downloads = [] } = useDownloads();
  const nameOf = useSiteNames();
  const canGet = useCanChange()("");
  const { displayName: name, releases } = wanted.song ? wanted.song : wanted.publication;
  // The library can have the pack of a song, and not the song.
  const pack = wanted.song ? packOf(wanted.song.song) : wanted.publication.pack;
  const [first] = releases;
  const download = downloadOf(downloads, wanted);
  if (pack !== "") return <InLibrary name={name} pack={pack} song={wanted.song?.song} />;
  // One that is done, and whose pack is gone again, can come a second time.
  const isDone = download?.state === Download_State.SUCCEEDED;
  if (isDone && download.packs[0] !== undefined)
    return <InLibrary name={name} pack={download.packs[0]} song={wanted.song && download.song} />;
  if (download && !isDone) return <DownloadProgress download={download} />;
  if (first === undefined) return null;
  const isAlone = releases.length === 1;
  // No site offers this song by itself.
  const isWholePack = wanted.song && wanted.publication?.releases.includes(first);
  return (
    <span className="inline-flex shrink-0">
      <Button
        variant="outline"
        className={isAlone ? "w-32 px-2" : "w-23 rounded-r-none px-2"}
        aria-label={isWholePack ? `Get the pack of ${name}` : `Get ${name}`}
        title={canGet ? undefined : "Only an Editor can get something"}
        disabled={!canGet}
        onClick={() => onGet({ release: first })}
      >
        <DownloadIcon />
        {isWholePack ? "Pack" : "Get"}
      </Button>
      {!isAlone && (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="outline"
              size="icon"
              className="-ml-px rounded-l-none"
              aria-label={`Choose the site for ${name}`}
              disabled={!canGet}
            >
              <ChevronDownIcon />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {releases.map((release, index) => (
              <DropdownMenuItem key={release} onSelect={() => onGet({ release })}>
                Get from {nameOf(siteOf(release))}
                {index === 0 && <span className="text-muted-foreground">(default)</span>}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </span>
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
