import { counted } from "@/components/counted";
import type { LevelCount } from "@/gen/api/grooverr/v1/level_count_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import type { LevelRange } from "@/songs/levels";

/** Each row has the same places for the same levels, so that a list can be compared at a glance. Few charts are above the last. */
const PLACES = Array.from({ length: 20 }, (_, index) => index + 1);

const NAMES = new Map([
  [StepsType.DANCE_SINGLE, "Singles"],
  [StepsType.DANCE_DOUBLE, "Doubles"],
]);

type LevelBarsProps = LevelRange & {
  /** How many charts there are at each level. Empty if nobody knows. */
  levels: LevelCount[];
};

/** How many charts a pack has at each level, so small that it fits in a row. Those that a person looks for have a color. */
export function LevelBars({ levels, min, max }: LevelBarsProps) {
  const kinds = kindsOf(levels);
  const [most] = kinds;
  if (!most) return null;
  const bars = PLACES.map((place) =>
    most.own.reduce((sum, { level, chartCount }) => (placeOf(level) === place ? sum + chartCount : sum), 0),
  );
  const highest = Math.max(...bars);
  const isWanted = (place: number) =>
    (min !== undefined || max !== undefined) && place >= placeOf(min ?? 0) && place <= placeOf(max ?? Infinity);
  const label = kinds
    .map(({ name, total, ...range }) => `${name}: level ${rangeText(range, " to ")}, ${counted(total, "chart")}`)
    .join(". ");
  return (
    <span title={label} className="flex min-w-0 flex-1 items-center gap-2">
      <svg
        viewBox={`0 0 ${PLACES.length} 100`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        className="h-4 max-w-24 min-w-10 flex-1 border-b"
      >
        {bars.map((count, index) => {
          // One chart beside many is still there.
          const height = count === 0 ? 0 : Math.max(12, (count / highest) * 100);
          return (
            <rect
              key={index}
              x={index}
              y={100 - height}
              width={0.8}
              height={height}
              className={isWanted(index + 1) ? "fill-primary" : "fill-muted-foreground/60"}
            />
          );
        })}
      </svg>
      <span aria-hidden className="shrink-0 text-xs text-muted-foreground tabular-nums">
        {levelsText(levels)}
      </span>
    </span>
  );
}

/** A level means something else in doubles, so each kind of steps is apart. The one that most of the charts have is first. */
function kindsOf(levels: LevelCount[]) {
  return [...Map.groupBy(levels, ({ stepsType }) => stepsType)]
    .map(([stepsType, own]) => ({
      name: NAMES.get(stepsType) ?? "Other steps",
      own,
      total: own.reduce((sum, { chartCount }) => sum + chartCount, 0),
      lowest: Math.min(...own.map(({ level }) => level)),
      highest: Math.max(...own.map(({ level }) => level)),
    }))
    .toSorted((a, b) => b.total - a.total);
}

/** The lowest and the highest level, such as `7–9` or `7–9 doubles`. Empty if nobody knows. */
export function levelsText(levels: LevelCount[]): string {
  const [most] = kindsOf(levels);
  if (!most) return "";
  return rangeText(most, "–") + (most.name === "Singles" ? "" : ` ${most.name.toLowerCase()}`);
}

function placeOf(level: number): number {
  return Math.min(Math.max(level, 1), PLACES.length);
}

function rangeText({ lowest, highest }: { lowest: number; highest: number }, to: string): string {
  return lowest === highest ? String(lowest) : `${lowest}${to}${highest}`;
}
