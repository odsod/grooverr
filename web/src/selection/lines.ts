import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { type SongWithCharts, stepsIn } from "@/songs/songs";

export type Level = { chart: string; difficulty: Difficulty; level: number };

/** What is selected: a song with its levels, the lowest first, or one chart as a song with only that level. */
export type Line = { id: string; song: string; name: string; artist: string; levels: Level[] };

export function lineOfSong({ song, charts }: SongWithCharts): Line {
  const levels = charts.flatMap((chart) => {
    const steps = stepsIn(song, chart);
    return steps ? [{ chart: chart.path, difficulty: steps.difficulty, level: steps.level }] : [];
  });
  return { id: song.path, song: song.path, name: song.displayName, artist: song.artist, levels };
}

/** The list shows a chart once, with its first song. */
export function lineOfChart({ path, displayName, artist, steps: [steps] }: Chart): Line {
  const levels = steps ? [{ chart: path, difficulty: steps.difficulty, level: steps.level }] : [];
  return { id: path, song: steps?.song ?? "", name: displayName, artist, levels };
}

/** The level at a difficulty, or else at the next easier one that the song has, or else its easiest. */
export function levelNear(levels: Level[], wanted: Difficulty): Level | undefined {
  const byDifficulty = levels.toSorted((a, b) => a.difficulty - b.difficulty);
  return byDifficulty.findLast(({ difficulty }) => difficulty <= wanted) ?? byDifficulty[0];
}

type Range = { min?: number | undefined; max?: number | undefined };

/** The same, but of the levels that a filter asks for, if the song has one. */
export function levelWithin(levels: Level[], wanted: Difficulty, { min = 0, max = Infinity }: Range) {
  const fitting = levels.filter(({ level }) => level >= min && level <= max);
  return levelNear(fitting.length > 0 ? fitting : levels, wanted);
}

/** The difficulties that at least one of the songs has, the easiest first. An edit has no place of its own, so none of them. */
export function difficultiesIn(lines: Line[]): Difficulty[] {
  const all = new Set(lines.flatMap(({ levels }) => levels.map(({ difficulty }) => difficulty)));
  all.delete(Difficulty.EDIT);
  return [...all].toSorted((a, b) => a - b);
}
