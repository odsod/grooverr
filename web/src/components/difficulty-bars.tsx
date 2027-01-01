import { DIFFICULTY_NAMES } from "@/components/difficulty-names";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** In the order of the levels of a song. A song can have many edits, so they have no bar. */
const PLACES = [Difficulty.BEGINNER, Difficulty.EASY, Difficulty.MEDIUM, Difficulty.HARD, Difficulty.CHALLENGE];

export type DifficultyBarsProps = {
  /** What the numbers are, for a person who hears the page. */
  name: string;
  /** Those that are known, also of edits. */
  values: { difficulty: Difficulty; value: number }[];
  /** A full bar. It is the same in all rows, so that they can be compared. */
  top: number;
  format: (value: number) => string;
  /** From the lowest to the highest one, such as `1.3–10.8`. */
  range: string;
  /** What a press on the row does. The keyboard has the row for it. */
  onPress?: (() => void) | undefined;
};

/** A number of each difficulty of a song, so small that it fits in a row, and their range. */
export function DifficultyBars({ name, values, top, format, range, onPress }: DifficultyBarsProps) {
  if (values.length === 0) return null;
  const label = values.map(({ difficulty, value }) => `${DIFFICULTY_NAMES[difficulty]} ${format(value)}`).join(", ");
  return (
    // Above the press of the row, so that the title shows.
    <button
      type="button"
      tabIndex={-1}
      title={label}
      onClick={onPress}
      className="relative flex w-full cursor-pointer items-center justify-end gap-2"
    >
      <svg
        viewBox={`0 0 ${PLACES.length} 100`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${name}: ${label}`}
        className="h-5 w-10 shrink-0 border-b"
      >
        {PLACES.map((place, index) => {
          const value = values.find(({ difficulty }) => difficulty === place)?.value ?? 0;
          // A little is still there.
          const height = value === 0 ? 0 : Math.min(100, Math.max(8, (value / top) * 100));
          return (
            <rect
              key={place}
              x={index + 0.1}
              y={100 - height}
              width={0.8}
              height={height}
              className="fill-muted-foreground/60"
            />
          );
        })}
      </svg>
      <span aria-hidden className="min-w-16 text-right whitespace-nowrap tabular-nums">
        {range}
      </span>
    </button>
  );
}
