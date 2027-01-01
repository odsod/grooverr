import type { ReactNode } from "react";

import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** Each difficulty has its own place, so that a person can read down one. */
const PLACES: Record<Difficulty, string> = {
  [Difficulty.DIFFICULTY_UNSPECIFIED]: "",
  [Difficulty.BEGINNER]: "col-start-1",
  [Difficulty.EASY]: "col-start-2",
  [Difficulty.MEDIUM]: "col-start-3",
  [Difficulty.HARD]: "col-start-4",
  [Difficulty.CHALLENGE]: "col-start-5",
  [Difficulty.EDIT]: "",
};

/** In rem. */
export const LEVELS_WIDTH = 10.5;

/** So wide must each level be. It is over the next one by its slant. */
export const LEVEL_CLASS = "w-10 text-base";

type LevelPlacesProps = { levels: { key: string; difficulty: Difficulty; chip: ReactNode }[] };

/** The levels of a song in a table. A song can have many edits, so they go below. */
export function LevelPlaces({ levels }: LevelPlacesProps) {
  const edits = levels.filter(({ difficulty }) => difficulty === Difficulty.EDIT);
  const others = levels.filter(({ difficulty }) => difficulty !== Difficulty.EDIT);
  return (
    <>
      {others.length > 0 && <Line name="Levels" levels={others} />}
      {edits.length > 0 && <Line name="Edits" levels={edits} />}
    </>
  );
}

function Line({ name, levels }: LevelPlacesProps & { name: string }) {
  return (
    <ul aria-label={name} className="grid grid-flow-row-dense grid-cols-[repeat(5,2rem)]">
      {levels.map(({ key, difficulty, chip }) => (
        <li key={key} className={PLACES[difficulty]}>
          {chip}
        </li>
      ))}
    </ul>
  );
}
