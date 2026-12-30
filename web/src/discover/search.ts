import { quote } from "@/api/filter";
import { counted } from "@/components/counted";
import { RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";
import { HIGHEST_LEVEL, type LevelRange, readLevel } from "@/songs/levels";

const TYPES = ["all", "packs", "songs"] as const;
const VIEWS = ["packs", "songs", "events", "artists"] as const;
export type View = (typeof VIEWS)[number];

/** The orders beside those of the rankings, by what the address says. */
export const ORDERS = {
  newest: { name: "Newest", orderBy: "-publish_time" },
  name: { name: "Name", orderBy: "display_name" },
  songs: { name: "Number of songs", orderBy: "-song_count" },
} as const;

/** What the address of Discover says: what to look at, the words or the filters, and what is open. */
export type DiscoverSearch = LevelRange & {
  q?: string | undefined;
  /** What of a search shows. */
  show?: (typeof TYPES)[number] | undefined;
  /** Packs, if not set. */
  view?: View | undefined;
  /** The path of a ranking, or one of `ORDERS`. */
  order?: string | undefined;
  /** The only site to look at. */
  site?: string | undefined;
  tag?: string | undefined;
  /** Also what the library has. */
  all?: true | undefined;
  /** The open event. */
  event?: string | undefined;
  /** The open step artist. */
  artist?: string | undefined;
  /** The words to find a step artist. */
  name?: string | undefined;
  /** The open publication. */
  pack?: string | undefined;
  /** The open song of a publication. */
  song?: string | undefined;
};

/** Reads the address. What makes no sense in it is left out. */
export function readDiscoverSearch(search: Record<string, unknown>): DiscoverSearch {
  const show = TYPES.find((each) => each === search.show);
  const view = VIEWS.find((each) => each === search.view);
  const min = readLevel(search.min);
  const max = readLevel(search.max);
  const texts = ["q", "name", "order", "site", "tag", "event", "artist", "pack", "song"].flatMap((key) => {
    const value = search[key];
    // The router reads `?q=303` as a number.
    return (typeof value === "string" || typeof value === "number") && value !== "" ? [[key, String(value)]] : [];
  });
  return {
    ...Object.fromEntries(texts),
    ...(show && { show }),
    ...(view && { view }),
    ...(min !== undefined && { min }),
    ...(max !== undefined && { max }),
    ...(search.all === true && { all: true as const }),
  };
}

/** If a person pasted the address of a file, and no words. */
export function isLink(q: string): boolean {
  return /^https?:\/\/\S+$/.test(q);
}

/** What each filter of the packs is without a choice. */
export const NO_FILTERS = { min: undefined, max: undefined, tag: undefined, all: undefined } satisfies DiscoverSearch;

/** So few charts at the levels of a person are not worth a pack. */
const ENOUGH_CHARTS = 10;

/** The packs that fit, as the `filter` of ListPublications. */
export function packFilter({ min, max, tag, site, all }: DiscoverSearch, ranking?: string): string {
  return [
    ranking !== undefined && `in_ranking(${quote(ranking)})`,
    !all && "pack == null",
    ...ofSite(site),
    (min !== undefined || max !== undefined) && `chart_count(${min ?? 0}, ${max ?? HIGHEST_LEVEL}) >= ${ENOUGH_CHARTS}`,
    tag !== undefined && `${quote(tag)} in tags`,
  ]
    .filter(Boolean)
    .join(" && ");
}

/** What fits some words, as the `filter` of ListPublications and ListPublicationSongs. It also finds what the library has. */
export function wordFilter(q: string, site: string | undefined): string {
  return [`search(${quote(q)})`, ...ofSite(site)].join(" && ");
}

/** The songs of a ranking that the library does not have. */
export function songFilter(ranking: string, site: string | undefined): string {
  return [`in_ranking(${quote(ranking)})`, "song == null", ...ofSite(site)].join(" && ");
}

function ofSite(site: string | undefined): string[] {
  return site === undefined ? [] : [`${quote(site)} in indexers`];
}

/** What is popular now, or else what is new. */
export function usualOrder(rankings: Ranking[]): string {
  const ofNow = rankings.find((ranking) => ranking.entryType === RankingEntry_Type.PACK && ranking.periodDays > 0);
  return ofNow?.path ?? "newest";
}

/** Such as `This week on Step Harbor`. */
export function rankingName({ displayName, periodDays }: Ranking, site: string): string {
  const name = periodDays === 0 ? displayName : periodDays === 7 ? "This week" : `Last ${counted(periodDays, "day")}`;
  return `${name} on ${site}`;
}
