import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import type { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { bitrateText, formatText } from "@/songs/audio";
import { bySong, type SongWithCharts, stepsIn } from "@/songs/songs";
import { syncText } from "@/sync/sync-words";

/** The open song in another pack. */
export type Copy = SongWithCharts & {
  /** Those of one steps type. `isSame` if the open song has the same steps at the same level. */
  levels: { path: string; difficulty: Difficulty; level: number; isSame: boolean }[];
  /** What differs besides the levels. */
  text: string;
};

/** Compares the copies of a song with it. `charts` are all charts of the song and of its copies. */
export function copiesOf(song: Song, songs: Song[], charts: Chart[], stepsType: StepsType): Copy[] {
  const [open, ...copies] = bySong([song, ...songs], charts);
  return copies.map((copy) => {
    const all = copy.charts.flatMap((chart) => {
      const steps = stepsIn(copy.song, chart);
      const own = stepsIn(song, chart);
      const isSame = own?.level === steps?.level && own?.difficulty === steps?.difficulty;
      return steps ? [{ chart, level: { ...steps, path: chart.path, isSame } }] : [];
    });
    const differs = [
      syncText(copy.song).text !== syncText(song).text && syncText(copy.song).text,
      musicText(copy.song) !== musicText(song) && musicText(copy.song),
    ].filter(Boolean);
    const isSame = all.length === open?.charts.length && all.every(({ level }) => level.isSame);
    return {
      ...copy,
      levels: all.filter(({ chart }) => chart.stepsType === stepsType).map(({ level }) => level),
      text: differs.length === 0 && isSame ? "Same as this one" : differs.join(" · "),
    };
  });
}

function musicText(song: Song): string {
  return [formatText(song), bitrateText(song)].filter(Boolean).join(" ") || "No music";
}

/** The chart to open in a copy: the same one, or else the nearest level of the same steps type. */
export function nearestChart({ song, charts }: SongWithCharts, open: Chart): Chart | undefined {
  const level = open.steps[0]?.level ?? 0;
  const distance = (chart: Chart) => {
    if (chart.path === open.path) return -1;
    const away = Math.abs((stepsIn(song, chart)?.level ?? 0) - level);
    return chart.stepsType === open.stepsType ? away : away + 1000;
  };
  return charts.toSorted((a, b) => distance(a) - distance(b))[0];
}
