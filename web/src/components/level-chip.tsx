import { cn } from "cn";

import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** How each slot of the game looks and is called. */
const SLOTS: Record<Difficulty, { name: string; color: string }> = {
  [Difficulty.DIFFICULTY_UNSPECIFIED]: { name: "Unknown", color: "bg-difficulty-edit" },
  [Difficulty.BEGINNER]: { name: "Beginner", color: "bg-difficulty-beginner" },
  [Difficulty.EASY]: { name: "Easy", color: "bg-difficulty-easy" },
  [Difficulty.MEDIUM]: { name: "Medium", color: "bg-difficulty-medium" },
  [Difficulty.HARD]: { name: "Hard", color: "bg-difficulty-hard" },
  [Difficulty.CHALLENGE]: { name: "Challenge", color: "bg-difficulty-challenge" },
  [Difficulty.EDIT]: { name: "Edit", color: "bg-difficulty-edit" },
};

type LevelChipProps = { difficulty: Difficulty; level: number; className?: string };

/** The level of a chart in the color of its slot. */
export function LevelChip({ difficulty, level, className }: LevelChipProps) {
  const slot = SLOTS[difficulty];
  return (
    <span
      title={slot.name}
      className={cn(
        "gloss slant inline-flex h-6 w-14 shrink-0 items-center justify-center font-display text-lg text-difficulty-foreground tabular-nums",
        slot.color,
        className,
      )}
    >
      <span className="sr-only">{slot.name} </span>
      {level}
    </span>
  );
}
