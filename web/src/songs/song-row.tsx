import { cn } from "cn";
import { useEffect, useRef } from "react";

import { formatBpm, formatLength } from "@/charts/format";
import { LevelChip } from "@/components/level-chip";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { type SongWithCharts, stepsIn } from "@/songs/songs";
import { useOpenDifficulty } from "@/songs/use-open-difficulty";

type SongRowProps = SongWithCharts & {
  /** The path of the open chart, also if it is not of this song. */
  open: string | undefined;
  onOpen: (chart: string) => void;
  /** Says the pack, in a list with songs of many. */
  withPack?: boolean;
  /** Levels outside these are pale. */
  levels?: { min?: number | undefined; max?: number | undefined };
};

/**
 * A song with all its levels. A press on the row opens the difficulty that is open now, as on the wheel, or else the lowest
 * level that fits.
 */
export function SongRow({ song, charts, open, onOpen, withPack = false, levels = {} }: SongRowProps) {
  const fits = (chart: Chart) => {
    const level = stepsIn(song, chart)?.level ?? 0;
    return level >= (levels.min ?? 0) && level <= (levels.max ?? Infinity);
  };
  const first = charts.find(fits) ?? charts[0];
  const openDifficulty = useOpenDifficulty(open);
  const openSong = () => {
    const difficulty = openDifficulty();
    const same = charts.find((chart) => fits(chart) && stepsIn(song, chart)?.difficulty === difficulty);
    const next = same ?? first;
    if (next) onOpen(next.path);
  };
  const isOpen = charts.some((chart) => chart.path === open);
  const row = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (isOpen) row.current?.scrollIntoView({ block: "nearest" });
  }, [isOpen]);
  return (
    // The margin is as high as the names of the series and the pack, which stay above the songs.
    <li ref={row} className="scroll-mt-21 [content-visibility:auto]">
      <div
        aria-current={isOpen}
        className={cn(
          "wheel relative flex min-h-12 items-center gap-3 border-b px-3 py-1.5",
          isOpen
            ? "bg-accent text-accent-foreground shadow-glow outline-2 -outline-offset-2 outline-ring"
            : "hover:bg-muted",
        )}
      >
        {/* The button covers the row, so that a press anywhere opens the song. */}
        <button
          type="button"
          disabled={!first}
          onClick={openSong}
          className="min-w-0 flex-1 cursor-pointer text-left outline-none after:absolute after:inset-0 after:rounded-[inherit] focus-visible:after:outline-2 focus-visible:after:outline-ring disabled:cursor-default"
        >
          <span className="block truncate font-medium">
            {song.displayName}
            {song.subtitle && <span className="font-normal text-muted-foreground"> {song.subtitle}</span>}
          </span>
          <span className="block truncate text-xs text-muted-foreground">
            {[song.artist, withPack && song.packDisplayName].filter(Boolean).join(" · ")}
          </span>
        </button>
        {first ? (
          <span className="hidden gap-4 pr-4 text-muted-foreground tabular-nums lg:flex">
            <span>{formatBpm(first)}</span>
            <span>{formatLength(first)}</span>
          </span>
        ) : (
          <span className="text-muted-foreground">No steps in this style</span>
        )}
        <span className="relative flex">
          {charts.map((chart) => {
            const steps = stepsIn(song, chart);
            return (
              steps && (
                <button
                  key={chart.path}
                  type="button"
                  aria-current={chart.path === open}
                  onClick={() => onOpen(chart.path)}
                  className={cn(
                    "-ml-2 cursor-pointer rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    !fits(chart) && "opacity-30",
                  )}
                >
                  <LevelChip difficulty={steps.difficulty} level={steps.level} className="w-10 text-base md:w-12" />
                </button>
              )
            );
          })}
        </span>
      </div>
    </li>
  );
}
