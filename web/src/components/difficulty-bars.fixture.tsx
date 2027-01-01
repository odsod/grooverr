import { DifficultyBars } from "@/components/difficulty-bars";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

const { BEGINNER, EASY, MEDIUM, HARD, CHALLENGE, EDIT } = Difficulty;
const bars = (range: string, ...values: [Difficulty, number][]) => (
  <DifficultyBars
    name="Steps"
    top={1200}
    values={values.map(([difficulty, value]) => ({ difficulty, value }))}
    range={range}
    format={(value) => value.toLocaleString("en")}
  />
);

export default (
  <div className="grid w-40 gap-4 rounded-lg border bg-card p-4">
    {bars("56–456", [BEGINNER, 56], [EASY, 163], [MEDIUM, 199], [HARD, 222], [CHALLENGE, 456])}
    {bars("350", [HARD, 350])}
    {bars("2–5,100", [MEDIUM, 2], [CHALLENGE, 4800], [EDIT, 5100])}
    {bars("0", [EASY, 0], [HARD, 0])}
  </div>
);
