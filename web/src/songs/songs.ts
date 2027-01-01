import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { isOpened, type Opened, type OpenSearch } from "@/songs/open-search";

/** A song with its charts of one style, the lowest level first. */
export type SongWithCharts = { song: Song; charts: Chart[] };

/** Puts the charts below their songs, in the order of the songs. One chart can be in several songs. */
export function bySong(songs: Song[], charts: Chart[]): SongWithCharts[] {
  const found = new Map(songs.map((song) => [song.path, { song, charts: new Array<Chart>() }]));
  for (const chart of charts) {
    for (const path of new Set(chart.steps.map((steps) => steps.song))) found.get(path)?.charts.push(chart);
  }
  return [...found.values()].map(({ song, charts: own }) => ({
    song,
    charts: own.toSorted((a, b) => levelIn(song, a) - levelIn(song, b)),
  }));
}

/** The steps of a chart as this song has them. Another song can say another level. */
export function stepsIn(song: Song, chart: Chart) {
  return chart.steps.find((steps) => steps.song === song.path);
}

function levelIn(song: Song, chart: Chart): number {
  return stepsIn(song, chart)?.level ?? 0;
}

/** The chart to open so many songs further on. As on the wheel, the difficulty stays if the song has it. */
export function chartFurther(songs: SongWithCharts[], open: OpenSearch, count: number): Opened | undefined {
  // Without an open one, the first song is one further on.
  const now = songs.findIndex(({ song, charts }) => charts.some((chart) => isOpened(open, song.path, chart.path)));
  const next = songs[Math.min(Math.max(now + count, 0), songs.length - 1)];
  const from = songs[now];
  const chart = from?.charts.find(({ path }) => path === open.chart);
  const difficulty = from && chart && stepsIn(from.song, chart)?.difficulty;
  const same = next?.charts.find((each) => stepsIn(next.song, each)?.difficulty === difficulty);
  const found = same ?? next?.charts[0];
  return next && found && { chart: found.path, song: next.song.path };
}
