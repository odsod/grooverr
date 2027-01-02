import { quote } from "@/api/filter";
import { keyOf } from "@/library/search";
import { HIGHEST_LEVEL, type LevelRange, readLevel } from "@/songs/levels";

const SHOWS = ["all", "events", "packs", "songs", "artists", "players"] as const;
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

/** The words that most packs have. The API has no list of all of them. */
export const TAGS = [
  "all-around",
  "compilation",
  "double",
  "fun",
  "mods",
  "single",
  "speed",
  "stream",
  "technical",
  "tournament",
];

/** What the address of Discover says: the tab, the words, the filters, the order, and what is open. */
export type DiscoverSearch = LevelRange & {
  /** Not set is all. */
  show?: Show | undefined;
  q?: string | undefined;
  event?: string | undefined;
  artist?: string | undefined;
  tag?: string | undefined;
  /** A player of a site who must have played it, or `ANYBODY`. */
  player?: string | undefined;
  type?: keyof typeof STEPS_TYPES | undefined;
  /** The site that must have it. */
  site?: string | undefined;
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
  const texts = ["q", "event", "artist", "tag", "player", "site", "order", "pack", "song"].flatMap((key) => {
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
export type Names = Record<"event" | "artist" | "player" | "site", (path: string) => string>;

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
const bySite = ({ site = "" }: DiscoverSearch) => `${quote(site)} in sites`;

/** All players whose plays Discover shows. */
export const ANYBODY = "sites/-/profiles/-";
const byPlayer = ({ player = "" }: DiscoverSearch) => `played_by(${quote(player)})`;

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
  {
    keys: ["player"],
    text: ({ player = "" }, names) => `Played by ${names.player(player)}`,
    packs: byPlayer,
    songs: byPlayer,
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
  ...Object.fromEntries(FILTERS.flatMap(({ keys }) => keys.map((key) => [key, undefined]))),
};

/** If somebody looks for something, and not at all there is. */
export function isNarrowed(search: DiscoverSearch): boolean {
  return search.q !== undefined || filtersOf(search).length > 0;
}

/** The kinds that all filters can be used for. */
export function kindsOf(search: DiscoverSearch): Kind[] {
  return SHOWS.filter((show) => show !== "all").filter((kind) => filtersOf(search).every((filter) => filter[kind]));
}

/** What fits the words and the filters, as the `filter` of the list of a kind. A song that is in several packs is there once. */
export function filterOf(kind: Kind, search: DiscoverSearch): string {
  const filters = filtersOf(search);
  return [
    search.q !== undefined && `search(${quote(search.q)})`,
    ...filters.map((filter) => filter[kind]?.(search)),
    kind === "songs" && !filters.some(({ isOfPack }) => isOfPack) && "!repeat",
  ]
    .filter(Boolean)
    .join(" && ");
}

export type Label = { text: string; without: DiscoverSearch };

/** The filters that are on, and how to take each one away. */
export function labelsOf(search: DiscoverSearch, names: Names): Label[] {
  return filtersOf(search).map(({ keys, text }) => ({
    text: text(search, names),
    without: Object.fromEntries(keys.map((key) => [key, undefined])),
  }));
}

/** If a filter leaves out what no site knows enough about. */
export function leavesOutUnknown(search: DiscoverSearch): boolean {
  return filtersOf(search).some(({ isOftenUnknown }) => isOftenUnknown);
}

export type Order = {
  value: string;
  name: string;
  orderBy?: string;
  /** The site that has the number. While it is off, nobody can sort by it. */
  site?: string;
};

const ARROWCLOUD = "sites/arrowcloud";
const MOST_PLAYED: Order = {
  value: "played",
  name: "Most played",
  orderBy: "-arrowcloud_weekly_play_count",
  site: ARROWCLOUD,
};
const BY_NAME: Order = { value: "name", name: "Name", orderBy: "display_name" };
/** The server does it by itself, if there is a player. */
const LAST_PLAYED: Order = { value: "last", name: "Last played" };
const MOST_PACKS: Order = { value: "packs", name: "Number of packs", orderBy: "-publication_count" };

/** The orders of each kind. The first one is the usual one. */
const ORDERS: Record<Kind, Order[]> = {
  events: [{ value: "time", name: "Time" }, MOST_PLAYED, MOST_PACKS, BY_NAME],
  packs: [
    MOST_PLAYED,
    {
      value: "players",
      name: "Most players",
      orderBy: "-arrowcloud_weekly_player_count",
      site: ARROWCLOUD,
    },
    {
      value: "popularity",
      name: "Popularity on ArrowCloud",
      orderBy: "-arrowcloud_popularity",
      site: ARROWCLOUD,
    },
    {
      value: "etterna",
      name: "Most played on Etterna Online",
      orderBy: "-etterna_online_play_count",
      site: "sites/etterna-online",
    },
    { value: "newest", name: "Newest", orderBy: "-publish_time" },
    BY_NAME,
    { value: "songs", name: "Number of songs", orderBy: "-song_count" },
    { value: "smallest", name: "Smallest download", orderBy: "size_bytes" },
  ],
  songs: [MOST_PLAYED, BY_NAME, { value: "artist", name: "Artist", orderBy: "artist" }],
  artists: [
    MOST_PLAYED,
    { value: "score", name: "Score on itgcontent.net", orderBy: "-itgcontent_score", site: "sites/itgcontent" },
    MOST_PACKS,
    { value: "newest", name: "Newest pack", orderBy: "-latest_publish_time" },
    BY_NAME,
  ],
  // The best match of the words first, and without words by name.
  players: [{ value: "match", name: "Best match" }],
};

/** The orders to choose from. `off` has the paths of the sites that are off. */
export function ordersOf(kind: Kind, { q, player }: DiscoverSearch, off: string[]): Order[] {
  const orders = ORDERS[kind].filter(({ site }) => site === undefined || !off.includes(site));
  if (player !== undefined && (kind === "packs" || kind === "songs")) orders.unshift(LAST_PLAYED);
  return kind === "songs" && q !== undefined ? [{ value: "match", name: "Best match" }, ...orders] : orders;
}

/** The chosen order, or the usual one if the kind does not have it. */
export function orderOf(kind: Kind, search: DiscoverSearch, off: string[]): Order {
  const orders = ordersOf(kind, search, off);
  return orders.find(({ value }) => value === search.order) ?? orders[0] ?? BY_NAME;
}

/** The fields of sites that are off. No list has a column for them. */
export function missingOf(kind: Kind, off: string[]): string[] {
  return ORDERS[kind].flatMap(({ site, orderBy }) =>
    site !== undefined && off.includes(site) && orderBy !== undefined ? orderBy.replace("-", "") : [],
  );
}
