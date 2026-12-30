import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { CompassIcon } from "lucide-react";
import { useEffect, useRef } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { PublicationFacts } from "@/discover/publication-facts";
import { usePublicationOf } from "@/discover/use-catalogue";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { songsOfStyle, usePackSongs } from "@/library/use-library";
import { usePlayStyle } from "@/songs/play-style";
import { SongRow } from "@/songs/song-row";
import { useSongKeys } from "@/songs/use-song-keys";

type PackRowProps = {
  pack: Pack;
  isOpen: boolean;
  onToggle: () => void;
  /** The path of the open chart. */
  chart: string | undefined;
  onChart: (chart: string) => void;
};

/** A pack, and its songs if it is open. */
export function PackRow({ pack, isOpen, onToggle, chart, onChart }: PackRowProps) {
  const { stepsType } = usePlayStyle();
  const row = useRef<HTMLLIElement>(null);
  // The pack that closes can be above this one, so the row would jump away.
  useEffect(() => {
    if (isOpen) row.current?.scrollIntoView();
  }, [isOpen]);
  return (
    <li ref={row} className="scroll-mt-9">
      <button
        type="button"
        aria-expanded={isOpen}
        onClick={onToggle}
        className={cn(
          "flex h-12 w-full cursor-pointer items-center gap-3 border-b px-3 text-left outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring",
          isOpen ? "sticky top-9 z-10 bg-accent text-accent-foreground" : "wheel hover:bg-muted",
        )}
      >
        <Banner url={pack.bannerUrl} />
        {/* Many names in a series start the same, so a phone shows two lines. */}
        <span className="line-clamp-2 min-w-0 flex-1 leading-tight font-medium wrap-anywhere md:line-clamp-1">
          {pack.displayName}
        </span>
        {pack.year > 0 && <span className="hidden text-muted-foreground tabular-nums md:block">{pack.year}</span>}
        <span className="text-muted-foreground tabular-nums">{counted(songsOfStyle(pack, stepsType), "song")}</span>
      </button>
      {isOpen && (
        <div className="border-l-4 border-primary">
          <OfSites pack={pack.path} />
          <PackSongs pack={pack} chart={chart} onChart={onChart} />
        </div>
      )}
    </li>
  );
}

/** What the sites know about the pack, and the way to it in Discover. Nothing if none has it. */
function OfSites({ pack }: { pack: string }) {
  const publication = usePublicationOf(pack);
  if (!publication) return null;
  const { path, displayName } = publication;
  return (
    <div className="flex flex-wrap items-start justify-between gap-x-8 gap-y-2 border-b p-3">
      <PublicationFacts publication={publication} />
      <Button asChild variant="ghost" className="h-8 px-2 text-primary">
        <Link to="/discover" search={{ q: displayName, show: "packs", pack: path }}>
          <CompassIcon />
          In Discover
        </Link>
      </Button>
    </div>
  );
}

function PackSongs({ pack, chart, onChart }: Pick<PackRowProps, "pack" | "chart" | "onChart">) {
  const { data: songs, error, refetch } = usePackSongs(pack.path);
  const { stepsType } = usePlayStyle();
  useSongKeys(songs ?? [], chart, onChart);
  if (error)
    return (
      <ErrorNotice
        error={error}
        action={
          <Button variant="outline" onClick={() => void refetch()}>
            Try again
          </Button>
        }
      />
    );
  // As high as the songs will be, so that nothing jumps when they come.
  if (!songs)
    return <div className="animate-pulse bg-muted" style={{ height: `${songsOfStyle(pack, stepsType) * 3}rem` }} />;
  return (
    <ul aria-label={`Songs of ${pack.displayName}`}>
      {songs.map(({ song, charts }) => (
        <SongRow key={song.path} song={song} charts={charts} open={chart} onOpen={onChart} />
      ))}
    </ul>
  );
}

function Banner({ url }: { url: string }) {
  return url === "" ? (
    <span className="h-9 w-23 shrink-0 rounded-sm bg-muted" />
  ) : (
    <img src={url} alt="" loading="lazy" className="h-9 w-23 shrink-0 rounded-sm object-cover" />
  );
}
