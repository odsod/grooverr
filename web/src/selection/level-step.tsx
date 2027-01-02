import { useState } from "react";

import { counted } from "@/components/counted";
import { DIFFICULTY_NAMES } from "@/components/difficulty-names";
import { ErrorNotice } from "@/components/notice";
import { Segments } from "@/components/segments";
import { Select } from "@/components/select";
import { Button } from "@/components/ui/button";
import { difficultiesIn, type Level, levelNear, type Line } from "@/selection/lines";

/** A level of a selected song. */
export type Pick = Level & { song: string };

type LevelStepProps = {
  /** Songs with at least one level that can be chosen. */
  lines: Line[];
  /** The level that a song starts with. */
  startAt: (levels: Level[]) => Level | undefined;
  /** If all levels of each song can be taken together. */
  canAll?: boolean;
  /** What the button says, such as `Give 4 hearts`. */
  goName: (count: number) => string;
  onGo: (picks: Pick[]) => void;
  isPending: boolean;
  error: Error | null;
  onBack: () => void;
  backName: string;
};

const ALL = "all";

/** Asks for a level of each song: one difficulty for all, and a menu for each. */
export function LevelStep(props: LevelStepProps) {
  const { lines, startAt, canAll = false, goName, onGo, isPending, error, onBack, backName } = props;
  const [chosen, setChosen] = useState(() => chartsOf(lines, startAt));
  const [isAll, setIsAll] = useState(false);
  const difficulties = difficultiesIn(lines);
  // Two difficulties never give the same levels, because at least one song has each.
  const forAll = difficulties.find((difficulty) =>
    lines.every((line) => levelNear(line.levels, difficulty)?.chart === chosen.get(line.id)),
  );
  const picks = lines.flatMap(({ id, song, levels }) =>
    levels.filter(({ chart }) => isAll || chart === chosen.get(id)).map((level) => ({ ...level, song })),
  );
  const options = [
    ...difficulties.map((difficulty) => ({ value: String(difficulty), name: DIFFICULTY_NAMES[difficulty] })),
    ...(canAll ? [{ value: ALL, name: "All levels" }] : []),
  ];
  const choose = (value: string) => {
    setIsAll(value === ALL);
    const wanted = difficulties.find((difficulty) => String(difficulty) === value);
    if (wanted !== undefined) setChosen(chartsOf(lines, (levels) => levelNear(levels, wanted)));
  };
  return (
    <>
      <Segments
        label="Level for all songs"
        options={options}
        value={isAll ? ALL : String(forAll ?? "")}
        onChange={choose}
      />
      {isAll ? (
        <p>{counted(lines.length, "song")} with all levels.</p>
      ) : (
        <ul aria-label="Level of each song" className="max-h-[50dvh] overflow-y-auto rounded-lg border bg-card">
          {lines.map(({ id, name, artist, levels }) => {
            const level = levels.find(({ chart }) => chart === chosen.get(id));
            const isOther = forAll !== undefined && level?.difficulty !== forAll;
            return (
              <li
                key={id}
                className="flex min-h-12 items-center gap-3 border-b px-3 py-1.5 [content-visibility:auto] last:border-b-0"
              >
                <div className="min-w-0 flex-1">
                  <div className="truncate font-medium">{name}</div>
                  <div className="truncate text-xs text-muted-foreground">
                    {isOther ? `It has no ${DIFFICULTY_NAMES[forAll]}` : artist}
                  </div>
                </div>
                <Select
                  aria-label={`Level of ${name}`}
                  className="w-32 shrink-0"
                  value={chosen.get(id)}
                  onChange={({ target }) => setChosen(new Map(chosen).set(id, target.value))}
                >
                  {levels.map(({ chart, difficulty, level: number }) => (
                    <option key={chart} value={chart}>
                      {number} {DIFFICULTY_NAMES[difficulty]}
                    </option>
                  ))}
                </Select>
              </li>
            );
          })}
        </ul>
      )}
      {error && <ErrorNotice error={error} />}
      <div className="flex justify-between gap-2">
        <Button variant="outline" onClick={onBack}>
          {backName}
        </Button>
        <Button disabled={isPending} onClick={() => onGo(picks)}>
          {goName(picks.length)}
        </Button>
      </div>
    </>
  );
}

/** The chosen chart of each song. */
function chartsOf(lines: Line[], levelOf: (levels: Level[]) => Level | undefined): Map<string, string> {
  return new Map(lines.map(({ id, levels }) => [id, levelOf(levels)?.chart ?? ""]));
}
