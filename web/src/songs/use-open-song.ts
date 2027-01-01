import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Opened, OpenSearch } from "@/songs/open-search";
import { type SongWithCharts, stepsIn } from "@/songs/songs";
import { useOpenDifficulty } from "@/songs/use-open-difficulty";

export type SongLine = SongWithCharts & {
  /** What is open, also if it is not of these songs. */
  open: OpenSearch;
  onOpen: (next: Opened) => void;
  /** Levels outside these are pale. */
  levels?: { min?: number | undefined; max?: number | undefined };
};

/** Opens the difficulty that is open now, as on the wheel, or else the lowest level that fits. Not set without a chart. */
export function useOpenSong(line: SongLine): (() => void) | undefined {
  const { song, charts, open, onOpen } = line;
  const first = firstOf(line);
  const openDifficulty = useOpenDifficulty(open);
  if (!first) return undefined;
  return () => {
    const difficulty = openDifficulty();
    const same = charts.find((chart) => fits(line, chart) && stepsIn(song, chart)?.difficulty === difficulty);
    onOpen({ chart: (same ?? first).path, song: song.path });
  };
}

export function fits({ song, levels = {} }: SongLine, chart: Chart): boolean {
  const level = stepsIn(song, chart)?.level ?? 0;
  return level >= (levels.min ?? 0) && level <= (levels.max ?? Infinity);
}

export function firstOf(line: SongLine): Chart | undefined {
  return line.charts.find((chart) => fits(line, chart)) ?? line.charts[0];
}
