import { quote } from "@/api/filter";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import type { PackGroup } from "@/library/use-library";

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
const FIELDS = ["display_name", "level", "max_bpm", "length_seconds", "stats.peak_notes_per_second"] as const;
export type SortField = (typeof FIELDS)[number];
export type ChartSort = SortField | `-${SortField}`;
const SORTS = FIELDS.flatMap((field): ChartSort[] => [field, `-${field}`]);

/** What the address of the library says: what to search for, and what is open. */
export type LibrarySearch = {
  q?: string | undefined;
  min?: number | undefined;
  max?: number | undefined;
  bpm?: keyof typeof BPMS | undefined;
  length?: keyof typeof LENGTHS | undefined;
  played?: keyof typeof PLAYED | undefined;
  /** Only those with a heart. */
  heart?: true | undefined;
  /** Which type of result shows. It is there in each search, also in one without words. */
  show?: (typeof TYPES)[number] | undefined;
  sort?: ChartSort | undefined;
  pack?: string | undefined;
  chart?: string | undefined;
};

const HIGHEST_LEVEL = 99;

/** Reads the address. What makes no sense in it is left out. */
export function readLibrarySearch(search: Record<string, unknown>): LibrarySearch {
  const { q, pack, chart } = search;
  const bpm = keyOf(BPMS, search.bpm);
  const length = keyOf(LENGTHS, search.length);
  const played = keyOf(PLAYED, search.played);
  const show = TYPES.find((type) => type === search.show);
  const sort = SORTS.find((each) => each === search.sort);
  const min = readLevel(search.min);
  const max = readLevel(search.max);
  return {
    // The router reads `?q=303` as a number.
    ...((typeof q === "string" || typeof q === "number") && q !== "" && { q: String(q) }),
    ...(min !== undefined && { min }),
    ...(max !== undefined && { max }),
    ...(bpm && { bpm }),
    ...(length && { length }),
    ...(played && { played }),
    ...(search.heart === true && { heart: true as const }),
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

function keyOf<Key extends string>(options: Record<Key, unknown>, value: unknown): Key | undefined {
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

/** A level, or nothing if it is none. */
function readLevel(value: unknown): number | undefined {
  const level = value === "" || value === null ? Number.NaN : Number(value);
  return Number.isInteger(level) && level >= 0 && level <= HIGHEST_LEVEL ? level : undefined;
}

/** The charts of one style that fit the search, as the `filter` of ListCharts. */
export function chartFilter(search: LibrarySearch, stepsType: StepsType): string {
  const { min, max } = search;
  const parts = [`steps_type == "${StepsType[stepsType]}"`, ...sharedFilters(search)];
  const levels = [min !== undefined && `s.level >= ${min}`, max !== undefined && `s.level <= ${max}`].filter(Boolean);
  if (levels.length > 0) parts.push(`steps.exists(s, ${levels.join(" && ")})`);
  return parts.join(" && ");
}

/** The songs that fit the search, as the `filter` of ListSongs. One level that fits is enough. */
export function songFilter(search: LibrarySearch, stepsType: StepsType): string {
  const { min, max } = search;
  const steps = [`s.steps_type == "${StepsType[stepsType]}"`];
  if (min !== undefined) steps.push(`s.level >= ${min}`);
  if (max !== undefined) steps.push(`s.level <= ${max}`);
  return [`steps.exists(s, ${steps.join(" && ")})`, ...sharedFilters(search)].join(" && ");
}

/** What each filter is without a choice. */
export const NO_FILTERS = {
  min: undefined,
  max: undefined,
  bpm: undefined,
  length: undefined,
  played: undefined,
  heart: undefined,
} satisfies LibrarySearch;

export function hasFilter({ min, max, bpm, length, played, heart }: LibrarySearch): boolean {
  return [min, max, bpm, length, played, heart].some((value) => value !== undefined);
}

/** If the page shows what a search finds, and not the whole library. */
export function isSearch(search: LibrarySearch): boolean {
  return search.q !== undefined || search.show !== undefined || hasFilter(search);
}

/** The packs that have all words in their name or the name of their series, as `search()` of the API reads words. */
export function findPacks(groups: PackGroup[], { q = "" }: LibrarySearch): PackGroup[] {
  const words = plain(q).split(/\s+/);
  return groups
    .map((group) => ({
      ...group,
      packs: group.packs.filter((pack) => {
        const name = plain(`${pack.displayName} ${group.path && group.name}`);
        return words.every((word) => name.includes(word));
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
