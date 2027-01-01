/** The chart that is open. The same one can be in the songs of several packs, so this says of which song it is, if that is known. */
export type Opened = { chart: string | undefined; song: string | undefined };

export const CLOSED: Opened = { chart: undefined, song: undefined };

/** The address of a list of songs: what is open. */
export type OpenSearch = Partial<Opened>;

export function readOpenSearch({ chart, song }: Record<string, unknown>): OpenSearch {
  if (typeof chart !== "string") return {};
  return { chart, ...(typeof song === "string" && { song }) };
}

/** If this chart of this song is the open one. An old link does not say the song. */
export function isOpened({ chart, song }: OpenSearch, ofSong: string, path: string): boolean {
  return path === chart && (song === undefined || song === ofSong);
}
