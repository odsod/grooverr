import { LevelChoice } from "@/components/level-choice";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

const { BEGINNER, EASY, MEDIUM, HARD, CHALLENGE, EDIT } = Difficulty;
const all = [BEGINNER, EASY, MEDIUM, HARD, CHALLENGE, EDIT].map((difficulty, index) => ({
  chart: `charts/${index}`,
  difficulty,
  level: index * 2 + 1,
}));

export default (
  <div className="grid w-74 gap-4">
    <LevelChoice levels={all.slice(0, 5)} chosen="charts/0" onChoose={() => {}} />
    <LevelChoice levels={all} chosen="charts/3" onChoose={() => {}} />
    <LevelChoice levels={all.slice(3, 4)} chosen={undefined} onChoose={() => {}} />
  </div>
);
