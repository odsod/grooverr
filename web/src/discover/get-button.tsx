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
import { type Offer, siteOf } from "@/discover/offer";
import { downloadOf, useDownloads, type Wanted } from "@/discover/use-downloads";
import { useSiteNames } from "@/discover/use-releases";
import { Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { AddManyButton } from "@/playlists/add-many";
import { useCanChange } from "@/playlists/use-can-change";

type GetButtonProps = { offer: Offer; onGet: (wanted: Wanted) => void };

/** One press gets it from the default site. Then the button is the progress, and then the way to it (ADR-0033). */
export function GetButton({ offer, onGet }: GetButtonProps) {
  const { data: downloads = [] } = useDownloads();
  const nameOf = useSiteNames();
  const canGet = useCanChange()("");
  const { name, releases, pack, packRelease } = offer;
  const download = downloadOf(downloads, offer);
  if (pack !== "") return <InLibrary name={name} pack={pack} song={offer.song} isSong={packRelease !== ""} />;
  // One that is done, and whose pack is gone again, can come a second time.
  const isDone = download?.state === Download_State.SUCCEEDED;
  if (isDone && download.packs[0] !== undefined)
    return <InLibrary name={name} pack={download.packs[0]} song={download.song} isSong={packRelease !== ""} />;
  if (download && !isDone) return <DownloadProgress download={download} />;
  const isAlone = releases.length === 1;
  return (
    <span className="inline-flex shrink-0">
      <Button
        variant="outline"
        className={isAlone ? "w-32 px-2" : "w-23 rounded-r-none px-2"}
        aria-label={`Get ${name}`}
        title={canGet ? undefined : "Only an Editor can get something"}
        disabled={!canGet}
        onClick={() => onGet({ release: releases[0] })}
      >
        <DownloadIcon />
        Get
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
  /** Empty for a pack, or if nobody knows which song of the pack it is. */
  song: string;
  isSong: boolean;
};

/** The way to what the library has, and to put it on a playlist at once. */
export function InLibrary({ name, pack, song, isSong }: InLibraryProps) {
  const isKnown = song !== "" || !isSong;
  return (
    <span className="inline-flex w-32 shrink-0 justify-end">
      <Button asChild variant="ghost" className="flex-1 px-1 text-muted-foreground">
        <Link to="/library" search={{ pack }} aria-label={`${name} is in the library`}>
          <CheckIcon />
          In library
        </Link>
      </Button>
      {isKnown && <AddManyButton name={name} pack={pack} {...(song !== "" && { song })} />}
    </span>
  );
}
