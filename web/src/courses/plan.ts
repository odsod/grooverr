import type { Stage } from "@/courses/use-courses";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { type SongWithCharts, stepsIn } from "@/songs/songs";

export type CoursePlan = {
  level: number;
  count: number;
  /** Two easier songs first, and one last. */
  isGentle: boolean;
};

/** Takes songs of a list for a course, in the order of the list. No song comes twice. A level that is not there is left out. */
export function planCourse(songs: SongWithCharts[], { level, count, isGentle }: CoursePlan): Stage[] {
  // From three songs, so that at least one has the level.
  const isShort = count < 4;
  const levels = Array.from({ length: count }, (_, index) => {
    if (!isGentle || isShort) return level;
    if (index === 0 || index === count - 1) return level - 2;
    return index === 1 ? level - 1 : level;
  });
  const used = new Set<string>();
  return levels.flatMap((wanted) => {
    for (const each of songs) {
      if (used.has(each.song.path)) continue;
      const stage = stageAt(each, wanted);
      if (stage) {
        used.add(stage.song);
        return [stage];
      }
    }
    return [];
  });
}

/** A course names its charts by difficulty, and a song can have many edits, so none of them. */
export function stageAt({ song, charts }: SongWithCharts, level: number): Stage | undefined {
  const steps = charts
    .map((chart) => stepsIn(song, chart))
    .find((each) => each?.level === level && each.difficulty !== Difficulty.EDIT);
  return steps && { song: song.path, difficulty: steps.difficulty };
}

export function shuffled<T>(items: T[]): T[] {
  return items
    .map((item) => ({ item, order: Math.random() }))
    .toSorted((a, b) => a.order - b.order)
    .map(({ item }) => item);
}
