import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

export type Previewed = {
  /** The path of a song in the library, or of a release that a site has. */
  song: string;
  /** The chosen steps, by `keyOf`. If not set, those of `difficulty`. */
  chart?: string | undefined;
  /** It stays from song to song. */
  difficulty?: Difficulty | undefined;
};

/** A song of a list that has a preview. */
export type ListedSong = {
  song: string;
  /** Those to choose from, the lowest level first. Empty for a release, which names no charts. */
  charts: { chart: string; difficulty: Difficulty | undefined }[];
};

/**
 * Where the preview is in a list, or -1. A song can be in it twice, so `last` wins if it still fits. The same chart can be in
 * two packs, and is then the same place.
 */
export function placeIn(songs: ListedSong[], { song, chart }: Previewed, last = -1): number {
  const hasChart = (each: ListedSong | undefined) => each?.charts.some((own) => own.chart === chart) ?? false;
  const isSong = (each: ListedSong | undefined) => each?.song === song;
  for (const fits of [hasChart, isSong]) {
    if (fits(songs[last])) return last;
    const found = songs.findIndex(fits);
    if (found !== -1) return found;
  }
  return -1;
}

/** The place of the next other song, or with -1 of the previous one. A list of charts can have a song several times in a row. */
export function placeBeside(songs: ListedSong[], place: number, step: 1 | -1): number | undefined {
  const from = songs[place];
  if (!from) return undefined;
  for (let at = place + step; at >= 0 && at < songs.length; at += step) if (songs[at]?.song !== from.song) return at;
  return undefined;
}

/** What to play of a song: the same difficulty if it has that, or else its lowest level. */
export function previewOf({ song, charts }: ListedSong, difficulty: Difficulty | undefined): Previewed {
  return { song, ...(charts.find((each) => each.difficulty === difficulty) ?? charts[0]) };
}
