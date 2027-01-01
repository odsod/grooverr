import { cn } from "cn";
import { useState } from "react";

import type { LevelTrend } from "@/scores/progress";

/** The least room between the names of two lines, in percent of the height. */
const NAME_ROOM = 11;

type LevelTrendsProps = {
  /** The lowest level first. */
  trends: LevelTrend[];
  /** The level whose plays show. Not set for all plays. */
  chosen: number | undefined;
};

/** How the typical score went from day to day, with a line for each level. A higher level is stronger. */
export function LevelTrends({ trends, chosen }: LevelTrendsProps) {
  // A finger cannot point, so a press says what a point is.
  const [pressed, setPressed] = useState<string>();
  const points = trends.flatMap((trend) => trend.points);
  if (points.length === 0)
    return <p className="mt-3 text-xs text-muted-foreground">A line for each level shows after the first pass.</p>;
  const days = points.map(({ day }) => day).toSorted();
  const [firstDay = "", lastDay = ""] = [days[0], days.at(-1)];
  const percents = points.map(({ percent }) => percent);
  const high = Math.max(10, Math.ceil(Math.max(...percents) / 10) * 10);
  const low = Math.min(high - 10, Math.floor(Math.min(...percents) / 10) * 10);
  const xOf = (day: string) =>
    firstDay === lastDay
      ? 50
      : ((Date.parse(day) - Date.parse(firstDay)) / (Date.parse(lastDay) - Date.parse(firstDay))) * 100;
  const yOf = (percent: number) => ((high - percent) / (high - low)) * 100;
  const lines = trends.map(({ level, points: own }, index) => ({
    level,
    color: colorOf(trends.length === 1 ? 0.5 : index / (trends.length - 1)),
    isQuiet: chosen !== undefined && chosen !== level,
    placed: own.map((point) => ({ ...point, x: xOf(point.day), y: yOf(point.percent) })),
  }));
  const namePlaces = spread(lines.map(({ placed }) => placed.at(-1)?.y ?? 0));
  return (
    <figure aria-label="Typical score of each day" className="mt-3 text-xs text-muted-foreground tabular-nums">
      <figcaption>Typical score of each day, from the passed plays</figcaption>
      <div className="relative mt-3 mr-20 ml-11 h-40">
        {tens(low, high).map((percent) => (
          <div key={percent} className="absolute w-full border-t border-border/50" style={{ top: `${yOf(percent)}%` }}>
            <span className="absolute right-full mr-2 -translate-y-1/2 whitespace-nowrap">{format(percent)}</span>
          </div>
        ))}
        {lines.map(({ level, color, isQuiet, placed }, index) => {
          const last = placed.at(-1);
          const nameY = namePlaces[index] ?? 0;
          return (
            <div key={level} className={cn("absolute inset-0", isQuiet && "opacity-25")} style={{ color }}>
              <svg
                viewBox="0 0 100 100"
                preserveAspectRatio="none"
                aria-hidden
                className="absolute size-full overflow-visible fill-none stroke-current"
              >
                <polyline
                  points={placed.map(({ x, y }) => `${x},${y}`).join(" ")}
                  className="stroke-2"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  vectorEffect="non-scaling-stroke"
                />
                {last && (
                  <line
                    x1={last.x}
                    y1={last.y}
                    x2={102}
                    y2={nameY}
                    strokeDasharray="1 4"
                    vectorEffect="non-scaling-stroke"
                  />
                )}
              </svg>
              <ul aria-label={`Level ${level}`}>
                {placed.map(({ day, percent, isNewLevel, x, y }) => {
                  const text = `Level ${level}, ${day}: ${format(percent)}${isNewLevel ? ", first pass at this level" : ""}`;
                  return (
                    // The place to point at is larger than the dot.
                    <li key={day} className="absolute -translate-1/2" style={{ left: `${x}%`, top: `${y}%` }}>
                      <button
                        type="button"
                        title={text}
                        onClick={() => setPressed(text)}
                        className="grid size-6 cursor-pointer place-items-center rounded-full outline-none focus-visible:ring-2 focus-visible:ring-ring"
                      >
                        {isNewLevel ? (
                          <NewLevelDot />
                        ) : (
                          <span className="size-2 rounded-full bg-current ring-2 ring-card" />
                        )}
                        <span className="sr-only">{text}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
              {last && (
                <span
                  aria-hidden
                  className="absolute left-full ml-3 flex -translate-y-1/2 items-center gap-1.5 whitespace-nowrap"
                  style={{ top: `${nameY}%` }}
                >
                  <span className="size-2 rounded-full bg-current" />
                  <span className="font-display text-foreground">{level}</span>
                  <span className="text-muted-foreground">{format(last.percent)}</span>
                </span>
              )}
            </div>
          );
        })}
      </div>
      <div className="mt-2 mr-20 ml-11 flex justify-between">
        <span>{firstDay}</span>
        {firstDay !== lastDay && <span>{lastDay}</span>}
      </div>
      {pressed !== undefined && <output className="mt-2 block text-foreground">{pressed}</output>}
    </figure>
  );
}

/** The day of the first pass at a level that is higher than all before. */
export function NewLevelDot() {
  return (
    <span className="grid size-4 place-items-center rounded-full border-2 border-current bg-card">
      <span className="size-1.5 rounded-full bg-current" />
    </span>
  );
}

/** From a quiet color at 0, over the main color, to a strong one at 1. All can be seen on a card in both modes. */
function colorOf(strength: number): string {
  return strength <= 0.5
    ? `color-mix(in oklab, var(--primary) ${strength * 200}%, var(--input))`
    : `color-mix(in oklab, var(--foreground) ${(strength - 0.5) * 160}%, var(--primary))`;
}

/** Moves the names of the lines apart where they would cover each other. The answer has the order of `places`. */
function spread(places: number[]): number[] {
  const room = Math.min(NAME_ROOM, 100 / Math.max(1, places.length - 1));
  const moved = [...places];
  const order = places.map((_, index) => index).toSorted((a, b) => (places[a] ?? 0) - (places[b] ?? 0));
  let next = -Infinity;
  for (const index of order) {
    next = Math.max(places[index] ?? 0, next);
    moved[index] = next;
    next += room;
  }
  // The last ones may now be below the chart.
  next = 100;
  for (const index of order.toReversed()) {
    next = Math.min(moved[index] ?? 0, next);
    moved[index] = next;
    next -= room;
  }
  return moved;
}

function tens(low: number, high: number): number[] {
  return Array.from({ length: (high - low) / 10 + 1 }, (_, index) => low + index * 10);
}

function format(percent: number): string {
  return `${Math.round(percent)} %`;
}
