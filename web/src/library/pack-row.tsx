import { useHotkeys } from "@tanstack/react-hotkeys";
import { cn } from "cn";
import { useEffect, useRef } from "react";

import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { usePackSongs } from "@/library/use-library";
import { shortcuts } from "@/shortcuts";
import { SongRow } from "@/songs/song-row";
import { chartFurther } from "@/songs/songs";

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
        <span className="text-muted-foreground tabular-nums">
          {pack.songCount} {pack.songCount === 1 ? "song" : "songs"}
        </span>
      </button>
      {isOpen && <PackSongs pack={pack} chart={chart} onChart={onChart} />}
    </li>
  );
}

function PackSongs({ pack, chart, onChart }: Pick<PackRowProps, "pack" | "chart" | "onChart">) {
  const { data: songs, error, refetch } = usePackSongs(pack.path);
  const move = (count: number) => {
    const next = songs && chartFurther(songs, chart, count);
    if (next !== undefined) onChart(next);
  };
  useHotkeys([
    { hotkey: shortcuts.next, callback: () => move(1) },
    { hotkey: shortcuts.previous, callback: () => move(-1) },
    { hotkey: shortcuts.nextPage, callback: () => move(10) },
    { hotkey: shortcuts.previousPage, callback: () => move(-10) },
    { hotkey: shortcuts.first, callback: () => move(-Infinity) },
  ]);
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
  if (!songs) return <div className="animate-pulse bg-muted" style={{ height: `${pack.songCount * 3}rem` }} />;
  return (
    <ul aria-label={`Songs of ${pack.displayName}`} className="border-l-4 border-primary">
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
