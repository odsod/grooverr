import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { LevelStep } from "@/selection/level-step";
import { type Level, levelNear, type Line } from "@/selection/lines";

const line = (name: string, artist: string, ...levels: [Difficulty, number][]): Line => ({
  id: name,
  song: name,
  name,
  artist,
  levels: levels.map(([difficulty, level]) => ({ chart: `${name} ${level}`, difficulty, level })),
});
const { EASY, MEDIUM, HARD, CHALLENGE, EDIT } = Difficulty;
const lines = [
  line("Glass Runner", "The Low Tides", [EASY, 4], [MEDIUM, 6], [HARD, 9]),
  line("A Title That Is Much Too Long for the Small Screen of a Phone", "Ida Volt", [MEDIUM, 6], [EDIT, 11]),
  line("Neon Harbor", "Kite Parade", [HARD, 9], [CHALLENGE, 12]),
];

/** With hearts, and as it waits for a course. */
export default (
  <div className="grid gap-8">
    {[false, true].map((isPending) => (
      <div key={String(isPending)} className="grid w-88 gap-4">
        <LevelStep
          lines={lines}
          startAt={(levels: Level[]) => levelNear(levels, HARD)}
          canAll={!isPending}
          goName={(count) => `Give ${count} hearts`}
          onGo={() => {}}
          isPending={isPending}
          error={null}
          onBack={() => {}}
          backName="Back"
        />
      </div>
    ))}
  </div>
);
