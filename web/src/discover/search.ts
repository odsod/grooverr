import { quote } from "@/api/filter";
import { counted } from "@/components/counted";
import { RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";
import { keyOf } from "@/library/search";
import { HIGHEST_LEVEL, type LevelRange, readLevel } from "@/songs/levels";

const SHOWS = ["all", "events", "packs", "songs", "artists"] as const;
/** The tabs. */
export type Show = (typeof SHOWS)[number];
export type Kind = Exclude<Show, "all">;

/** The steps that a person can look for, by their names in the API. */
export const STEPS_TYPES = {
  DANCE_SINGLE: { name: "Singles" },
  DANCE_DOUBLE: { name: "Doubles" },
  DANCE_SOLO: { name: "Solo" },
  PUMP_SINGLE: { name: "Pump singles" },
  PUMP_DOUBLE: { name: "Pump doubles" },
};

export const SIZES = {
  small: { name: "Below 10 songs", filter: "song_count < 10" },
  normal: { name: "10 to 29 songs", filter: "song_count >= 10 && song_count < 30" },
  large: { name: "30 songs and up", filter: "song_count >= 30" },
};

/** The value of `list` that takes the usual top list away. */
export const NO_LIST = "none";

/** What the address of Discover says: the tab, the words, the filters, the order, and what is open. */
export type DiscoverSearch = LevelRange & {
  /** Not set is all. */
  show?: Show | undefined;
  q?: string | undefined;
  event?: string | undefined;
  artist?: string | undefined;
  tag?: string | undefined;
  type?: keyof typeof STEPS_TYPES | undefined;
  /** The site that must have it. */
  site?: string | undefined;
  /** The path of a ranking, or `NO_LIST`. */
  list?: string | undefined;
  /** The first and the last year. */
  from?: number | undefined;
  to?: number | undefined;
  size?: keyof typeof SIZES | undefined;
  /** Only what the library does not have. */
  missing?: true | undefined;
  /** The `value` of one of `ordersOf`. */
  order?: string | undefined;
  /** The open publication. */
  pack?: string | undefined;
  /** The open song of a publication. */
  song?: string | undefined;
};

/** Reads the address. What makes no sense in it is left out. */
export function readDiscoverSearch(search: Record<string, unknown>): DiscoverSearch {
  const texts = ["q", "event", "artist", "tag", "site", "list", "order", "pack", "song"].flatMap((key) => {
    const value = search[key];
    // The router reads `?q=303` as a number.
    return (typeof value === "string" || typeof value === "number") && value !== "" ? [[key, String(value)]] : [];
  });
  const found: DiscoverSearch = {
    ...Object.fromEntries(texts),
    show: SHOWS.find((each) => each === search.show),
    type: keyOf(STEPS_TYPES, search.type),
    size: keyOf(SIZES, search.size),
    min: readLevel(search.min),
    max: readLevel(search.max),
    from: readYear(search.from),
    to: readYear(search.to),
    missing: search.missing === true || undefined,
  };
  return Object.fromEntries(Object.entries(found).filter(([, value]) => value !== undefined));
}

function readYear(value: unknown): number | undefined {
  const year = Number(value);
  return Number.isInteger(year) && year >= 1000 && year <= 9999 ? year : undefined;
}

/** If a person pasted the address of a file, and no words. */
export function isLink(q: string): boolean {
  return /^https?:\/\/\S+$/.test(q);
}

/** The names of what the address has only as a path. */
export type Names = Record<"event" | "artist" | "site" | "list", (path: string) => string>;

type Filter = {
  /** What it is in the address. It is on if one of them is set. */
  keys: (keyof DiscoverSearch)[];
  text: (search: DiscoverSearch, names: Names) => string;
  /** No site says it for some packs and songs, which are then left out. */
  isOftenUnknown?: true;
  /** It leaves out packs. A song of another pack must then show, also if a more played pack has the same one. */
  isOfPack?: true;
} & {
  /** What it asks of each kind, in the `filter` of its list. A kind without it has no tab while the filter is on. */
  [kind in Kind]?: (search: DiscoverSearch) => string;
};

const byEvent = ({ event = "" }: DiscoverSearch) => `event == ${quote(event)}`;
const byTag = ({ tag = "" }: DiscoverSearch) => `${quote(tag)} in tags`;
const bySite = ({ site = "" }: DiscoverSearch) => `${quote(site)} in indexers`;

/** All filters, in the order of their labels. */
const FILTERS: Filter[] = [
  {
    keys: ["event"],
    text: ({ event = "" }, names) => names.event(event),
    isOfPack: true,
    packs: byEvent,
    songs: byEvent,
  },
  {
    keys: ["artist"],
    text: ({ artist = "" }, names) => `Steps by ${names.artist(artist)}`,
    isOfPack: true,
    // Also those with only some songs by them.
    packs: ({ artist = "" }) => `(${quote(artist)} in step_artists || has_songs_by(${quote(artist)}))`,
    songs: ({ artist = "" }) => `${quote(artist)} in step_artists`,
  },
  { keys: ["tag"], text: ({ tag = "" }) => tag, isOftenUnknown: true, isOfPack: true, packs: byTag, songs: byTag },
  {
    keys: ["min", "max"],
    text: ({ min, max }) => `Level ${min === max ? min : `${min ?? 0}–${max ?? ""}`}`,
    isOftenUnknown: true,
    packs: ({ min = 0, max = HIGHEST_LEVEL, type }) =>
      `chart_count(${type ? `${quote(type)}, ` : ""}${min}, ${max}) >= 1`,
    songs: ({ min = 0, max = HIGHEST_LEVEL }) => `min_level <= ${max} && max_level >= ${min}`,
  },
  {
    keys: ["type"],
    text: ({ type }) => (type ? STEPS_TYPES[type].name : ""),
    isOftenUnknown: true,
    packs: ({ type = "" }) => `${quote(type)} in steps_types`,
  },
  {
    keys: ["site"],
    text: ({ site = "" }, names) => `On ${names.site(site)}`,
    isOfPack: true,
    packs: bySite,
    songs: bySite,
  },
  {
    keys: ["from"],
    text: ({ from }) => `From ${from}`,
    isOftenUnknown: true,
    packs: ({ from }) => `publish_time >= timestamp("${from}-01-01T00:00:00Z")`,
    events: ({ from }) => `year >= ${from}`,
  },
  {
    keys: ["to"],
    text: ({ to }) => `Until ${to}`,
    isOftenUnknown: true,
    packs: ({ to = 0 }) => `publish_time < timestamp("${to + 1}-01-01T00:00:00Z")`,
    events: ({ to }) => `year <= ${to}`,
  },
  {
    keys: ["size"],
    text: ({ size }) => (size ? SIZES[size].name : ""),
    isOftenUnknown: true,
    packs: ({ size }) => (size ? SIZES[size].filter : ""),
  },
  {
    keys: ["missing"],
    text: () => "Not in my library",
    packs: () => "pack == null",
    songs: () => "song == null",
  },
];

function filtersOf(search: DiscoverSearch): Filter[] {
  return FILTERS.filter(({ keys }) => keys.some((key) => search[key] !== undefined));
}

/** Without words and filters. */
export const NO_FILTERS: DiscoverSearch = {
  q: undefined,
  list: undefined,
  ...Object.fromEntries(FILTERS.flatMap(({ keys }) => keys.map((key) => [key, undefined]))),
};

const ENTRY_TYPES: Partial<Record<RankingEntry_Type, Kind>> = {
  [RankingEntry_Type.PACK]: "packs",
  [RankingEntry_Type.SONG]: "songs",
  [RankingEntry_Type.STEP_ARTIST]: "artists",
};

/** The ranking that somebody chose. */
function chosenList({ list }: DiscoverSearch, rankings: Ranking[]): Ranking | undefined {
  return rankings.find(({ path }) => path === list);
}

/** If somebody looks for something, and not at all there is. */
export function isNarrowed(search: DiscoverSearch, rankings: Ranking[]): boolean {
  return search.q !== undefined || filtersOf(search).length > 0 || chosenList(search, rankings) !== undefined;
}

/** The kinds that all filters can be used for. */
export function kindsOf(search: DiscoverSearch, rankings: Ranking[]): Kind[] {
  const list = chosenList(search, rankings);
  return SHOWS.filter((show) => show !== "all").filter(
    (kind) => filtersOf(search).every((filter) => filter[kind]) && (!list || ENTRY_TYPES[list.entryType] === kind),
  );
}

/** The top list of a kind: the chosen one. As long as nothing is chosen, step artists have the first one, because it says who is popular. */
export function listOf(search: DiscoverSearch, kind: Kind, rankings: Ranking[]): Ranking | undefined {
  if (kind === "artists" && search.list === undefined && !isNarrowed(search, rankings))
    return rankings.find((each) => ENTRY_TYPES[each.entryType] === kind);
  return chosenList(search, rankings);
}

/** What fits the words and the filters, as the `filter` of the list of a kind. A song that is in several packs is there once. */
export function filterOf(kind: Kind, search: DiscoverSearch, ranking?: Ranking): string {
  const filters = filtersOf(search);
  return [
    search.q !== undefined && `search(${quote(search.q)})`,
    ranking && `in_ranking(${quote(ranking.path)})`,
    ...filters.map((filter) => filter[kind]?.(search)),
    kind === "songs" && !ranking && !filters.some(({ isOfPack }) => isOfPack) && "!repeat",
  ]
    .filter(Boolean)
    .join(" && ");
}

export type Label = { text: string; without: DiscoverSearch };

/** The filters that are on, and how to take each one away. */
export function labelsOf(search: DiscoverSearch, ranking: Ranking | undefined, names: Names): Label[] {
  const labels = filtersOf(search).map(({ keys, text }) => ({
    text: text(search, names),
    without: Object.fromEntries(keys.map((key) => [key, undefined])),
  }));
  return ranking ? [...labels, { text: names.list(ranking.path), without: { list: NO_LIST } }] : labels;
}

/** If a filter leaves out what no site knows enough about. */
export function leavesOutUnknown(search: DiscoverSearch): boolean {
  return filtersOf(search).some(({ isOftenUnknown }) => isOftenUnknown);
}

export type Order = { value: string; name: string; orderBy?: string };

const MOST_PLAYED: Order = { value: "played", name: "Most played", orderBy: "-weekly_play_count" };
const AS_IN_LIST: Order = { value: "list", name: "As in the list" };
const BEST_MATCH: Order = { value: "match", name: "Best match" };
const BY_NAME: Order = { value: "name", name: "Name", orderBy: "display_name" };
const BY_ARTIST: Order = { value: "artist", name: "Artist", orderBy: "artist" };

/** Events and step artists have the plays of their packs. */
const MOST_PLAYED_PACKS: Order = { ...MOST_PLAYED, orderBy: "-publication_weekly_play_count" };
const MOST_PACKS: Order = { value: "packs", name: "Number of packs", orderBy: "-publication_count" };

/** The orders of a kind. The first one is the usual one. */
export function ordersOf(kind: Kind, { q }: DiscoverSearch, ranking: Ranking | undefined): Order[] {
  const asInList = ranking ? [AS_IN_LIST] : [];
  const orders: Record<Kind, Order[]> = {
    events: [{ value: "time", name: "Time" }, MOST_PLAYED_PACKS, MOST_PACKS, BY_NAME],
    packs: [
      ...asInList,
      MOST_PLAYED,
      { value: "newest", name: "Newest", orderBy: "-publish_time" },
      BY_NAME,
      { value: "songs", name: "Number of songs", orderBy: "-song_count" },
    ],
    songs: [...(ranking || q === undefined ? asInList : [BEST_MATCH]), MOST_PLAYED, BY_NAME, BY_ARTIST],
    artists: [
      ...asInList,
      MOST_PLAYED_PACKS,
      MOST_PACKS,
      { value: "newest", name: "Newest pack", orderBy: "-latest_publish_time" },
      BY_NAME,
    ],
  };
  return orders[kind];
}

/** The chosen order, or the usual one if the kind does not have it. */
export function orderOf(kind: Kind, search: DiscoverSearch, ranking: Ranking | undefined): Order {
  const orders = ordersOf(kind, search, ranking);
  return orders.find(({ value }) => value === search.order) ?? orders[0] ?? AS_IN_LIST;
}

/** Such as `This week on Step Harbor`. */
export function rankingName({ displayName, periodDays }: Ranking, site: string): string {
  const name = periodDays === 0 ? displayName : periodDays === 7 ? "This week" : `Last ${counted(periodDays, "day")}`;
  return `${name} on ${site}`;
}

/** The top lists to choose from, each name once: a site can have many with random songs. The one that is on is always there. */
export function topListsOf(rankings: Ranking[], list: string | undefined, nameOf: (ranking: Ranking) => string) {
  const isOn = ({ path }: Ranking) => path === list;
  const byName = new Map([...rankings, ...rankings.filter(isOn)].map((each) => [nameOf(each), each.path]));
  return [...byName].map(([name, value]) => ({ value, name }));
}
