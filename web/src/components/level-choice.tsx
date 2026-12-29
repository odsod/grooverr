import { LevelChip } from "@/components/level-chip";
import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

type LevelChoiceProps = {
  /** The levels of one song, by the paths of their charts. */
  levels: { chart: string; difficulty: Difficulty; level: number }[];
  /** The path of the chosen one. */
  chosen: string | undefined;
  onChoose: (chart: string) => void;
};

/** All levels of a song, to choose one. The five slots of the game fit in one row, also on a small phone: they get narrower. */
export function LevelChoice({ levels, chosen, onChoose }: LevelChoiceProps) {
  return (
    <ul className="flex flex-wrap gap-y-1 pl-2">
      {levels.map(({ chart, difficulty, level }) => (
        <li key={chart} className="-ml-2 max-w-16 grow basis-12">
          <button
            type="button"
            aria-current={chart === chosen}
            onClick={() => onChoose(chart)}
            className="relative block w-full cursor-pointer rounded-md border-2 border-transparent p-0.5 outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-ring aria-[current=true]:z-10 aria-[current=true]:border-ring"
          >
            <LevelChip difficulty={difficulty} level={level} className="w-full" />
          </button>
        </li>
      ))}
    </ul>
  );
}
