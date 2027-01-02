import { LevelChip } from "@/components/level-chip";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

const SLOTS = [
  Difficulty.BEGINNER,
  Difficulty.EASY,
  Difficulty.MEDIUM,
  Difficulty.HARD,
  Difficulty.CHALLENGE,
  Difficulty.EDIT,
];

export default (
  <div className="flex flex-wrap gap-2">
    {SLOTS.map((difficulty, index) => (
      <LevelChip key={difficulty} difficulty={difficulty} level={index * 3} />
    ))}
    {SLOTS.map((difficulty, index) => (
      <LevelChip key={difficulty} difficulty={difficulty} level={index * 3} isFaint />
    ))}
  </div>
);
