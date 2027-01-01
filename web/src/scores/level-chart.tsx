import { timestampMs } from "@bufbuild/protobuf/wkt";
import { cn } from "cn";

import type { PlayerStats_Level } from "@/gen/api/grooverr/v1/player_stats_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { LevelTrends, NewLevelDot } from "@/scores/level-trends";
import { type PlayWithWin, trendsOf } from "@/scores/progress";

/** The levels of one kind of steps, because a level means something else in doubles. */
const KINDS = [
  { name: "Singles", stepsType: StepsType.DANCE_SINGLE },
  { name: "Doubles", stepsType: StepsType.DANCE_DOUBLE },
];

type LevelChartProps = {
  levels: PlayerStats_Level[];
  /** If it is the level whose plays show. */
  isChosen: (level: PlayerStats_Level) => boolean;
  /** Not set for all plays. */
  onChoose: (level: PlayerStats_Level | undefined) => void;
  /** All plays, also those of other levels. Not set while they load. */
  plays: PlayWithWin[] | undefined;
};

/**
 * How many plays each level has, how many of them were passed, and how the scores went. A press shows only the plays of that
 * level. The kind of steps that was played last is first.
 */
export function LevelChart({ levels, isChosen, onChoose, plays }: LevelChartProps) {
  const kinds = KINDS.map(({ name, stepsType }) => ({
    name,
    bars: levels.filter((level) => level.stepsType === stepsType),
    trends: plays && trendsOf(plays, stepsType),
  }))
    .filter(({ bars }) => bars.length > 0)
    .toSorted((a, b) => lastPlay(b.bars) - lastPlay(a.bars));
  if (kinds.length === 0) return null;
  const open = levels.find(isChosen);
  const hasNewLevel = kinds.some(({ trends }) =>
    trends?.some(({ points }) => points.some((point) => point.isNewLevel)),
  );
  return (
    <section aria-label="Levels" className="shrink-0 rounded-lg border bg-card p-3 text-card-foreground">
      <div className="flex flex-wrap gap-x-8 gap-y-6">
        {kinds.map(({ name, bars, trends }) => (
          <section key={name} aria-label={name} className="min-w-0 flex-1 basis-80">
            <h2 className="font-display text-base">{name}</h2>
            <p className="mb-2 truncate text-xs text-muted-foreground tabular-nums">{summary(bars)}</p>
            <ul className="flex h-24 border-t pt-1">
              {bars.map((each) => (
                <li key={each.level} className="h-full max-w-12 min-w-0 flex-1">
                  <button
                    type="button"
                    title={describe(each)}
                    aria-label={`${name}, ${describe(each)}`}
                    aria-pressed={each === open}
                    onClick={() => onChoose(each === open ? undefined : each)}
                    className="group flex size-full cursor-pointer flex-col items-center gap-1 rounded-md outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring aria-pressed:bg-accent"
                  >
                    <span
                      className={cn(
                        "flex w-3/5 max-w-6 flex-1 flex-col justify-end",
                        open && open !== each && "opacity-40",
                      )}
                    >
                      {/* The gap keeps the two parts apart, also for a person who does not see the colors. */}
                      <span
                        className="flex flex-col gap-0.5 overflow-hidden rounded-t-sm"
                        style={{ height: `${(each.playCount / mostPlays(bars)) * 100}%` }}
                      >
                        <span className="bg-input" style={{ flexGrow: each.playCount - each.passCount }} />
                        <span className="bg-primary" style={{ flexGrow: each.passCount }} />
                      </span>
                    </span>
                    <span className="text-xs text-muted-foreground tabular-nums group-aria-pressed:text-foreground">
                      {each.level}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
            {trends && <LevelTrends trends={trends} chosen={open && bars.includes(open) ? open.level : undefined} />}
          </section>
        ))}
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
        <span className="flex-1 tabular-nums">{open && describe(open)}</span>
        {hasNewLevel && (
          <span className="flex items-center gap-1.5">
            <span className="text-primary">
              <NewLevelDot />
            </span>
            First pass at a new level
          </span>
        )}
        <Key color="bg-primary" name="Passed" />
        <Key color="bg-input" name="Failed" />
      </div>
    </section>
  );
}

/** The highest bar. Each kind has its own, or else the one with fewer plays has no bars to see. */
function mostPlays(bars: PlayerStats_Level[]): number {
  return Math.max(...bars.map(({ playCount }) => playCount));
}

function lastPlay(bars: PlayerStats_Level[]): number {
  return Math.max(...bars.map(({ lastPlayTime }) => (lastPlayTime ? timestampMs(lastPlayTime) : 0)));
}

function summary(bars: PlayerStats_Level[]): string {
  const plays = bars.reduce((sum, { playCount }) => sum + playCount, 0);
  const passed = bars.reduce((sum, { passCount }) => sum + passCount, 0);
  return `${passed} of ${plays} passed`;
}

function describe({ level, passCount, playCount }: PlayerStats_Level): string {
  return `Level ${level}: ${passCount} of ${playCount} passed`;
}

function Key({ color, name }: { color: string; name: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className={cn("size-2.5 rounded-xs", color)} />
      {name}
    </span>
  );
}
