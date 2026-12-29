import { counted } from "@/components/counted";
import { readRule } from "@/courses/rule";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Course, Course_Entry } from "@/gen/api/grooverr/v1/course_pb";
import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

/** What is played at one place of a course. */
export type Row = {
  name: string;
  about: string;
  /** The game picks the song. */
  isSurprise: boolean;
  min?: number | undefined;
  max?: number | undefined;
  difficulty?: Difficulty | undefined;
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
  return [
    counted(rows.length, "song"),
    seconds > 0 && `${Math.round(seconds / 60)} min${surprises > 0 ? ` + ${counted(surprises, "surprise")}` : ""}`,
    lifeCount > 0 && (lifeCount === 1 ? "1 life" : `${lifeCount} lives`),
    endless && "starts again at the end",
  ]
    .filter(Boolean)
    .join(" · ");
}
