import { quote } from "@/api/filter";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import type { PackGroup } from "@/library/use-library";
import { type LevelRange, readLevel } from "@/songs/levels";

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

const PLAYED = { yes: 'played_by("players/me")', no: '!played_by("players/me")' };

/** The orders of ListCharts that the list offers. `-` has the highest first. */
const FIELDS = [
  "display_name",
  "level",
  "max_bpm",
  "length_seconds",
  "stats.peak_notes_per_second",
  "stats.movement_rating",
] as const;
export type SortField = (typeof FIELDS)[number];
export type ChartSort = SortField | `-${SortField}`;
const SORTS = FIELDS.flatMap((field): ChartSort[] => [field, `-${field}`]);

/** Easier charts have no `movement_rating`. */
export const LOWEST_MOVEMENT = 7;

/** What the address of the library says: what to search for, and what is open. */
export type LibrarySearch = LevelRange & {
  q?: string | undefined;
  /** What a chart must play like, from and to. */
  likeMin?: number | undefined;
  likeMax?: number | undefined;
  bpm?: keyof typeof BPMS | undefined;
  length?: keyof typeof LENGTHS | undefined;
  played?: keyof typeof PLAYED | undefined;
  /** Only those with a heart. */
  heart?: true | undefined;
  /** The path of the event that the pack belongs to. */
  event?: string | undefined;
  /** What the sites call the pack. */
  tag?: string | undefined;
  /** Which type of result shows. It is there in each search, also in one without words. */
  show?: (typeof TYPES)[number] | undefined;
  sort?: ChartSort | undefined;
  pack?: string | undefined;
  chart?: string | undefined;
};

/** Reads the address. What makes no sense in it is left out. */
export function readLibrarySearch(search: Record<string, unknown>): LibrarySearch {
  const { q, event, tag, pack, chart } = search;
  const bpm = keyOf(BPMS, search.bpm);
  const length = keyOf(LENGTHS, search.length);
  const played = keyOf(PLAYED, search.played);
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
    ...(search.heart === true && { heart: true as const }),
    ...(typeof event === "string" && { event }),
    ...(typeof tag === "string" && { tag }),
    ...(show && { show }),
    ...(sort && { sort }),
    ...(typeof pack === "string" && { pack }),
    ...(typeof chart === "string" && { chart }),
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

/** The filters that songs and charts have in common. */
function sharedFilters({ q, bpm, length, played, heart }: LibrarySearch): string[] {
  return [
    q !== undefined && `search(${quote(q)})`,
    bpm && BPMS[bpm].filter,
    length && LENGTHS[length].filter,
    played && PLAYED[played],
    heart && 'favorited_by("players/me")',
  ].filter((part) => typeof part === "string");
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
  const { min, max, packs } = search;
  const steps = [`s.steps_type == "${StepsType[stepsType]}"`];
  if (min !== undefined) steps.push(`s.level >= ${min}`);
  if (max !== undefined) steps.push(`s.level <= ${max}`);
  steps.push(...movementFilters(search, stepsType, "s.stats"));
  const parts = [`steps.exists(s, ${steps.join(" && ")})`, ...sharedFilters(search)];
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
  heart: undefined,
  event: undefined,
  tag: undefined,
} satisfies LibrarySearch;

/** If it has a filter that is about songs and charts, so that no pack fits. */
export function hasSongFilter(search: LibrarySearch): boolean {
  const { min, max, likeMin, likeMax, bpm, length, played, heart } = search;
  return [min, max, likeMin, likeMax, bpm, length, played, heart].some((value) => value !== undefined);
}

export function hasPackFilter({ event, tag }: LibrarySearch): boolean {
  return event !== undefined || tag !== undefined;
}

export function hasFilter(search: LibrarySearch): boolean {
  return hasSongFilter(search) || hasPackFilter(search);
}

/** If the page shows what a search finds, and not the whole library. */
export function isSearch(search: LibrarySearch): boolean {
  return search.q !== undefined || search.show !== undefined || hasFilter(search);
}

/**
 * The packs of the chosen event and tag that have all words in their name or the name of their series, as `search()` of the API reads
 * words.
 */
export function findPacks(groups: PackGroup[], { q = "", event, tag }: LibrarySearch): PackGroup[] {
  const words = plain(q).split(/\s+/);
  return groups
    .map((group) => ({
      ...group,
      packs: group.packs.filter((pack) => {
        const name = plain(`${pack.displayName} ${group.path && group.name}`);
        const fits = (event === undefined || pack.event === event) && (tag === undefined || pack.tags.includes(tag));
        return fits && words.every((word) => name.includes(word));
      }),
    }))
    .filter((group) => group.packs.length > 0);
}

/** Without capitals and accents. */
function plain(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Mn}/gu, "")
    .toLowerCase()
    .trim();
}
