import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** What the slots of the game are called. */
export const DIFFICULTY_NAMES: Record<Difficulty, string> = {
  [Difficulty.DIFFICULTY_UNSPECIFIED]: "Unknown",
  [Difficulty.BEGINNER]: "Beginner",
  [Difficulty.EASY]: "Easy",
  [Difficulty.MEDIUM]: "Medium",
  [Difficulty.HARD]: "Hard",
  [Difficulty.CHALLENGE]: "Challenge",
  [Difficulty.EDIT]: "Edit",
};
