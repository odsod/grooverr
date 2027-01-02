import { quote } from "@/api/filter";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import type { PackGroup } from "@/library/use-library";
import { type LevelRange, readLevel } from "@/songs/levels";
import { type OpenSearch, readOpenSearch } from "@/songs/open-search";

const TYPES = ["all", "packs", "songs", "charts"] as const;

/** The highest BPM of a song counts, because that is what a player must keep up with. */
export const BPMS = {
  "0-119": { name: "Below 120 BPM", filter: "max_bpm < 120.0" },
  "120-139": { name: "120–139 BPM", filter: "max_bpm >= 120.0 && max_bpm < 140.0" },
  "140-159": { name: "140–159 BPM", filter: "max_bpm >= 140.0 && max_bpm < 160.0" },
  "160-179": { name: "160–179 BPM", filter: "max_bpm >= 160.0 && max_bpm < 180.0" },
  "180": { name: "180 BPM and up", filter: "max_bpm >= 180.0" },
};

export const LENGTHS = {
  short: { name: "Below 2 minutes", filter: "length_seconds < 120" },
  normal: { name: "2 to 3 minutes", filter: "length_seconds >= 120 && length_seconds < 180" },
  long: { name: "3 to 5 minutes", filter: "length_seconds >= 180 && length_seconds < 300" },
  marathon: { name: "5 minutes and up", filter: "length_seconds >= 300" },
};

/** The states of the sync, in the words of the page. */
export const SYNCS = {
  out: { name: "Out of sync", filter: 'sync_measurement.state == "OUT_OF_SYNC"' },
  in: { name: "In sync", filter: 'sync_measurement.state == "IN_SYNC"' },
  unsure: { name: "Not sure", filter: 'sync_measurement.state == "UNCERTAIN"' },
};

/** The formats of the music. Most songs have one of the first two. */
export const FORMATS = {
  mp3: { name: "MP3", filter: 'audio_format == "MP3"' },
  vorbis: { name: "Ogg Vorbis", filter: 'audio_format == "OGG_VORBIS"' },
  other: { name: "Other formats", filter: 'audio_format in ["WAV", "FLAC", "OPUS", "AUDIO_FORMAT_UNKNOWN"]' },
};

export const BITRATES = {
  "0-127": { name: "Below 128 kbit/s", filter: "audio_bitrate_kbps < 128" },
  "128-191": { name: "128–191 kbit/s", filter: "audio_bitrate_kbps >= 128 && audio_bitrate_kbps < 192" },
  "192-255": { name: "192–255 kbit/s", filter: "audio_bitrate_kbps >= 192 && audio_bitrate_kbps < 256" },
  "256": { name: "256 kbit/s and up", filter: "audio_bitrate_kbps >= 256" },
};

/** The formats of the simfile, the newest first. Grooverr reads no steps from the last two, so such a song has no style and no level. */
export const SIMFILES = {
  ssc: { name: "SSC", filter: 'simfile_format == "SSC"', hasSteps: true },
  sm: { name: "SM", filter: 'simfile_format == "SM"', hasSteps: true },
  dwi: { name: "DWI", filter: 'simfile_format == "DWI"', hasSteps: false },
  sma: { name: "SMA", filter: 'simfile_format == "SMA"', hasSteps: false },
};

const PLAYED = { yes: 'played_by("players/me")', no: '!played_by("players/me")' };

/** The orders of ListCharts that the list offers. `-` has the highest first. */
const FIELDS = [
  "display_name",
  "level",
  "max_bpm",
  "length_seconds",
  "stats.mean_notes_per_second",
  "stats.peak_notes_per_second",
  "stats.movement_rating",
  "play_count",
];
/** The orders of ListPacks that the tab of the packs offers. */
const PACK_FIELDS = ["display_name", "song_count", "play_count", "size_bytes", "create_time"];
const SORTS = [...new Set([...FIELDS, ...PACK_FIELDS])].flatMap((field) => [field, `-${field}`]);

/** The `order_by` of the packs. Without one, they are below their series. */
export function packOrder({ sort }: LibrarySearch): string | undefined {
  return PACK_FIELDS.includes(sort?.replace("-", "") ?? "") ? sort : undefined;
}

/** Easier charts have no `movement_rating`. */
export const LOWEST_MOVEMENT = 7;

/** What the address of the library says: what to search for, and what is open. */
export type LibrarySearch = LevelRange &
  OpenSearch & {
    q?: string | undefined;
    /** What a chart must play like, from and to. */
    likeMin?: number | undefined;
    likeMax?: number | undefined;
    bpm?: keyof typeof BPMS | undefined;
    length?: keyof typeof LENGTHS | undefined;
    played?: keyof typeof PLAYED | undefined;
    /** If the arrows are in time with the music. Only songs have it. */
    sync?: keyof typeof SYNCS | undefined;
    /** Of the music. Only songs have them. */
    format?: keyof typeof FORMATS | undefined;
    bitrate?: keyof typeof BITRATES | undefined;
    /** The format of the simfile. Only songs have it. */
    simfile?: keyof typeof SIMFILES | undefined;
    /** Only those with a heart. */
    heart?: true | undefined;
    /** The path of the event that the pack belongs to. */
    event?: string | undefined;
    /** What the sites call the pack. */
    tag?: string | undefined;
    /** The path of the song folder of the pack. */
    folder?: string | undefined;
    /** Which type of result shows. It is there in each search, also in one without words. */
    show?: (typeof TYPES)[number] | undefined;
    /** The `order_by` of the charts, or of the packs in their own tab. */
    sort?: string | undefined;
    pack?: string | undefined;
  };

/** Reads the address. What makes no sense in it is left out. */
export function readLibrarySearch(search: Record<string, unknown>): LibrarySearch {
  const { q, event, tag, folder, pack } = search;
  const bpm = keyOf(BPMS, search.bpm);
  const length = keyOf(LENGTHS, search.length);
  const played = keyOf(PLAYED, search.played);
  const sync = keyOf(SYNCS, search.sync);
  const format = keyOf(FORMATS, search.format);
  const bitrate = keyOf(BITRATES, search.bitrate);
  const simfile = keyOf(SIMFILES, search.simfile);
  const show = TYPES.find((type) => type === search.show);
  const sort = SORTS.find((each) => each === search.sort);
  const min = readLevel(search.min);
  const max = readLevel(search.max);
  const likeMin = readLevel(search.likeMin);
  const likeMax = readLevel(search.likeMax);
  return {
    // The router reads `?q=303` as a number.
    ...((typeof q === "string" || typeof q === "number") && q !== "" && { q: String(q) }),
    ...(min !== undefined && { min }),
    ...(max !== undefined && { max }),
    ...(likeMin !== undefined && { likeMin }),
    ...(likeMax !== undefined && { likeMax }),
    ...(bpm && { bpm }),
    ...(length && { length }),
    ...(played && { played }),
    ...(sync && { sync }),
    ...(format && { format }),
    ...(bitrate && { bitrate }),
    ...(simfile && { simfile }),
    ...(search.heart === true && { heart: true as const }),
    ...(typeof event === "string" && { event }),
    ...(typeof tag === "string" && { tag }),
    ...(typeof folder === "string" && { folder }),
    ...(show && { show }),
    ...(sort && { sort }),
    ...(typeof pack === "string" && { pack }),
    ...readOpenSearch(search),
  };
}

/** The keys of some options, with their type. */
export function keysOf<Key extends string>(options: Record<Key, unknown>): Key[] {
  return Object.keys(options).filter((key): key is Key => key in options);
}

export function keyOf<Key extends string>(options: Record<Key, unknown>, value: unknown): Key | undefined {
  // The router reads `?bpm=180` as a number.
  return keysOf(options).find((key) => key === String(value));
}

/** The filter for the words of a search, which packs, songs and charts all have. */
export function wordsFilter(q: string | undefined): string | undefined {
  return q === undefined ? undefined : `search(${quote(q)})`;
}

/** The filters that songs and charts have in common. */
function sharedFilters({ q, bpm, length, played, heart }: LibrarySearch): string[] {
  return [
    wordsFilter(q),
    bpm && BPMS[bpm].filter,
    length && LENGTHS[length].filter,
    played && PLAYED[played],
    heart && 'favorited_by("players/me")',
  ].filter((part) => typeof part === "string");
}

/** What only a song knows, and no chart. */
function onlySongFilters({ sync, format, bitrate, simfile }: LibrarySearch): string[] {
  return [
    sync && SYNCS[sync].filter,
    format && FORMATS[format].filter,
    bitrate && BITRATES[bitrate].filter,
    simfile && SIMFILES[simfile].filter,
  ].filter((part) => typeof part === "string");
}

/** If it asks for what no chart knows, so that it finds only songs. */
export function isOnlyForSongs(search: LibrarySearch): boolean {
  return onlySongFilters(search).length > 0;
}

/** What a chart must play like, where `stats` is that of the chart. 11.0 to 11.9 is an 11. Doubles have no such rating. */
function movementFilters({ likeMin, likeMax }: LibrarySearch, stepsType: StepsType, stats: string): string[] {
  if (stepsType !== StepsType.DANCE_SINGLE) return [];
  return [
    likeMin !== undefined && `${stats}.movement_rating >= ${likeMin}.0`,
    likeMax !== undefined && `${stats}.movement_rating < ${likeMax + 1}.0`,
  ].filter((part) => typeof part === "string");
}

/** A search with the paths of the packs to look in, because songs and charts do not know their event and tags. Not set for all. */
export type SongSearch = LibrarySearch & { packs?: string[] | undefined };

/** The charts of one style that fit the search, as the `filter` of ListCharts. */
export function chartFilter(search: SongSearch, stepsType: StepsType): string {
  const { min, max, packs } = search;
  if (isOnlyForSongs(search)) return "false";
  // `()` around no pack is not CEL.
  if (packs?.length === 0) return "false";
  const parts = [
    `steps_type == "${StepsType[stepsType]}"`,
    ...sharedFilters(search),
    ...movementFilters(search, stepsType, "stats"),
  ];
  const steps = [
    min !== undefined && `s.level >= ${min}`,
    max !== undefined && `s.level <= ${max}`,
    packs && `(${packs.map((pack) => `s.song.startsWith(${quote(`${pack}/`)})`).join(" || ")})`,
  ].filter(Boolean);
  if (steps.length > 0) parts.push(`steps.exists(s, ${steps.join(" && ")})`);
  return parts.join(" && ");
}

/** The songs that fit the search, as the `filter` of ListSongs. One level that fits is enough. */
export function songFilter(search: SongSearch, stepsType: StepsType): string {
  const { min, max, packs, simfile } = search;
  const hasSteps = !simfile || SIMFILES[simfile].hasSteps;
  const steps = hasSteps ? [`s.steps_type == "${StepsType[stepsType]}"`] : [];
  if (min !== undefined) steps.push(`s.level >= ${min}`);
  if (max !== undefined) steps.push(`s.level <= ${max}`);
  steps.push(...movementFilters(search, stepsType, "s.stats"));
  const parts = [...sharedFilters(search), ...onlySongFilters(search)];
  if (steps.length > 0) parts.unshift(`steps.exists(s, ${steps.join(" && ")})`);
  if (packs) parts.push(`pack in [${packs.map(quote).join(", ")}]`);
  return parts.join(" && ");
}

/** What each filter is without a choice. */
export const NO_FILTERS = {
  min: undefined,
  max: undefined,
  likeMin: undefined,
  likeMax: undefined,
  bpm: undefined,
  length: undefined,
  played: undefined,
  sync: undefined,
  format: undefined,
  bitrate: undefined,
  simfile: undefined,
  heart: undefined,
  event: undefined,
  tag: undefined,
  folder: undefined,
} satisfies LibrarySearch;

/** What a search asks for, in words, and the change that takes each of it away. `nameOf` is for an event and a song folder. */
export function labelsOf(search: LibrarySearch, nameOf: (path: string) => string) {
  const { q, min, max, likeMin, likeMax, bpm, length, played, sync, format, bitrate, simfile, heart } = search;
  const { event, tag, folder } = search;
  const labels: { text: string | undefined | false; without: LibrarySearch }[] = [
    { text: q, without: { q: undefined } },
    { text: rangeText("Level", min, max), without: { min: undefined, max: undefined } },
    { text: rangeText("Plays like", likeMin, likeMax), without: { likeMin: undefined, likeMax: undefined } },
    { text: bpm && BPMS[bpm].name, without: { bpm: undefined } },
    { text: length && LENGTHS[length].name, without: { length: undefined } },
    { text: played && (played === "yes" ? "Played" : "Not played"), without: { played: undefined } },
    { text: sync && SYNCS[sync].name, without: { sync: undefined } },
    { text: format && FORMATS[format].name, without: { format: undefined } },
    { text: bitrate && BITRATES[bitrate].name, without: { bitrate: undefined } },
    { text: simfile && SIMFILES[simfile].name, without: { simfile: undefined } },
    { text: heart && "Hearts", without: { heart: undefined } },
    { text: event && nameOf(event), without: { event: undefined } },
    { text: tag, without: { tag: undefined } },
    { text: folder && nameOf(folder), without: { folder: undefined } },
  ];
  return labels.flatMap(({ text, without }) => (text ? [{ text, without }] : []));
}

function rangeText(name: string, min: number | undefined, max: number | undefined): string | undefined {
  if (min === undefined && max === undefined) return undefined;
  return `${name} ${min === max ? min : [min ?? "0", max ?? ""].join("–")}`;
}

/** If it has a filter that is about songs and charts, so that no pack fits. */
export function hasSongFilter(search: LibrarySearch): boolean {
  const { min, max, likeMin, likeMax, bpm, length, played } = search;
  const isShared = [min, max, likeMin, likeMax, bpm, length, played].some((value) => value !== undefined);
  return isShared || isOnlyForSongs(search);
}

export function hasPackFilter({ event, tag, folder }: LibrarySearch): boolean {
  return event !== undefined || tag !== undefined || folder !== undefined;
}

export function hasFilter(search: LibrarySearch): boolean {
  return hasSongFilter(search) || hasPackFilter(search) || search.heart !== undefined;
}

/** If the page shows what a search finds, and not the whole library. */
export function isSearch(search: LibrarySearch): boolean {
  return search.q !== undefined || search.show !== undefined || hasFilter(search);
}

/** The packs of the chosen event, tag and song folder, those with a heart if it asks for that, and those that the server `found` for its words. */
export function findPacks(
  groups: PackGroup[],
  { event, tag, folder, heart }: LibrarySearch,
  { hearts, found }: { hearts?: ReadonlySet<string> | undefined; found?: string[] | undefined } = {},
): PackGroup[] {
  const ofWords = found && new Set(found);
  return groups
    .map((group) => ({
      ...group,
      packs: group.packs.filter(
        (pack) =>
          (event === undefined || pack.event === event) &&
          (tag === undefined || pack.tags.includes(tag)) &&
          (folder === undefined || pack.songFolder === folder) &&
          (!heart || hearts?.has(pack.path)) &&
          (!ofWords || ofWords.has(pack.path)),
      ),
    }))
    .filter((group) => group.packs.length > 0);
}
