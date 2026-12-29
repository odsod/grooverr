import { cn } from "cn";

import { DIFFICULTY_NAMES } from "@/components/difficulty-names";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** How each slot of the game looks. */
const COLORS: Record<Difficulty, string> = {
  [Difficulty.DIFFICULTY_UNSPECIFIED]: "bg-difficulty-edit",
  [Difficulty.BEGINNER]: "bg-difficulty-beginner",
  [Difficulty.EASY]: "bg-difficulty-easy",
  [Difficulty.MEDIUM]: "bg-difficulty-medium",
  [Difficulty.HARD]: "bg-difficulty-hard",
  [Difficulty.CHALLENGE]: "bg-difficulty-challenge",
  [Difficulty.EDIT]: "bg-difficulty-edit",
};

type LevelChipProps = { difficulty: Difficulty; level: number; className?: string };

/** The level of a chart in the color of its slot. */
export function LevelChip({ difficulty, level, className }: LevelChipProps) {
  return (
    <span
      title={DIFFICULTY_NAMES[difficulty]}
      className={cn(
        "gloss slant inline-flex h-6 w-14 shrink-0 items-center justify-center font-display text-lg text-difficulty-foreground tabular-nums",
        COLORS[difficulty],
        className,
      )}
    >
      <span className="sr-only">{DIFFICULTY_NAMES[difficulty]} </span>
      {level}
    </span>
  );
}
