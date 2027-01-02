import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { type SongWithCharts } from "@/songs/songs";

/** What is selected: a song with its levels, or one chart as a song with only that level. */
export type Line = { id: string; song: string };

export function lineOfSong({ song }: SongWithCharts): Line {
  return { id: song.path, song: song.path };
}

/** The list shows a chart once, with its first song. */
export function lineOfChart({ path, steps }: Chart): Line {
  return { id: path, song: steps[0]?.song ?? "" };
}
