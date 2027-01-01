import { LevelChip } from "@/components/level-chip";
import { LEVEL_CLASS, LevelPlaces } from "@/components/level-places";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

const level = (difficulty: Difficulty, value: number) => ({
  key: `${difficulty} ${value}`,
  difficulty,
  chip: <LevelChip difficulty={difficulty} level={value} className={LEVEL_CLASS} />,
});
const { BEGINNER, EASY, MEDIUM, HARD, CHALLENGE, EDIT } = Difficulty;

export default (
  <div className="grid gap-4">
    <LevelPlaces
      levels={[level(BEGINNER, 1), level(EASY, 3), level(MEDIUM, 6), level(HARD, 9), level(CHALLENGE, 12)]}
    />
    <LevelPlaces levels={[level(EASY, 4), level(CHALLENGE, 10)]} />
    <LevelPlaces levels={[level(HARD, 8), ...[9, 10, 11, 12, 13, 14].map((each) => level(EDIT, each))]} />
  </div>
);
