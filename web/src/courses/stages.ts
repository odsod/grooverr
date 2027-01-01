import { clearField, clone } from "@bufbuild/protobuf";

import { counted } from "@/components/counted";
import { readRule } from "@/courses/rule";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { type Course, type Course_Entry, Course_EntrySchema } from "@/gen/api/grooverr/v1/course_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** What is played at one place of a course. */
export type Row = {
  name: string;
  about: string;
  /** The game picks the song. */
  isSurprise: boolean;
  min?: number | undefined;
  max?: number | undefined;
  difficulty?: Difficulty | undefined;
  /** The path of the song, if the library has it. */
  song?: string | undefined;
  /** Not set for a surprise, and for a song that has no such chart in this style. */
  chart?: Chart | undefined;
};

/** What a person reads for each entry. `charts` are those of its songs, in one style. */
export function toRows(entries: Course_Entry[], charts: Chart[]): Row[] {
  return entries.map(({ pick, displayName, difficulty, minLevel, maxLevel }) => {
    const levels = maxLevel > 0 ? { min: minLevel, max: maxLevel } : {};
    if (pick.case === "rule") {
      const { parts, ...ofRule } = readRule(pick.value, { minLevel, maxLevel });
      return { name: "Any song", about: parts.join(" · "), isSurprise: true, ...ofRule };
    }
    if (pick.case !== "song")
      return { name: pick.value ?? "", about: "Not in the library", isSurprise: false, ...levels };
    for (const chart of charts) {
      const steps = chart.steps.find(
        (each) => each.song === pick.value && fits(each, { difficulty, minLevel, maxLevel }),
      );
      if (steps) {
        const { level } = steps;
        const about = chart.artist;
        return {
          name: displayName,
          about,
          isSurprise: false,
          min: level,
          max: level,
          difficulty: steps.difficulty,
          song: pick.value,
          chart,
        };
      }
    }
    return { name: displayName, about: "Not in this style", isSurprise: false, ...levels };
  });
}

type Wanted = Pick<Course_Entry, "difficulty" | "minLevel" | "maxLevel">;

/** An entry names a difficulty or a range of levels. */
function fits(steps: { difficulty: Difficulty; level: number }, { difficulty, minLevel, maxLevel }: Wanted): boolean {
  return maxLevel > 0 ? steps.level >= minLevel && steps.level <= maxLevel : steps.difficulty === difficulty;
}

/** Such as `8 songs · 17 min + 2 surprises · 3 lives`. */
export function sumUp({ lifeCount, endless }: Course, rows: Row[]): string {
  const seconds = rows.reduce((sum, { chart }) => sum + (chart?.lengthSeconds ?? 0), 0);
  const surprises = rows.filter(({ isSurprise }) => isSurprise).length;
  const unknown = rows.filter(({ isSurprise, chart }) => !isSurprise && !chart?.lengthSeconds).length;
  const more = [surprises > 0 && counted(surprises, "surprise"), unknown > 0 && `${unknown} of unknown length`];
  return [
    counted(rows.length, "song"),
    seconds > 0 && [`${Math.round(seconds / 60)} min`, ...more].filter(Boolean).join(" + "),
    lifeCount > 0 && (lifeCount === 1 ? "1 life" : `${lifeCount} lives`),
    endless && "starts again at the end",
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The entries as lines that can move. The same song can be there twice, so its count is in the ID. */
export function toItems(entries: Course_Entry[], rows: Row[]) {
  const seen = new Map<string, number>();
  return entries.flatMap((entry, index) => {
    const row = rows[index];
    if (!row) return [];
    const value = entry.pick.value ?? "";
    const count = (seen.get(value) ?? 0) + 1;
    seen.set(value, count);
    return [{ id: `${value}#${count}`, name: row.name, entry, row }];
  });
}

/** The levels of a song that a course can name, the lowest first. A song can have many edits, so none of them. */
export function difficultiesOf(song: string, charts: Chart[]): { difficulty: Difficulty; level: number }[] {
  return charts
    .flatMap(({ steps }) => steps.filter((each) => each.song === song && each.difficulty !== Difficulty.EDIT))
    .toSorted((a, b) => a.level - b.level);
}

/** The same entry with one difficulty, in place of what it asked for before. */
export function atDifficulty(entry: Course_Entry, difficulty: Difficulty): Course_Entry {
  const next = clone(Course_EntrySchema, entry);
  clearField(next, Course_EntrySchema.field.minLevel);
  clearField(next, Course_EntrySchema.field.maxLevel);
  return Object.assign(next, { difficulty });
}
