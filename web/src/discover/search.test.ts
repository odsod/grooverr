import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import {
  filterOf,
  kindsOf,
  labelsOf,
  leavesOutUnknown,
  listOf,
  NO_LIST,
  orderOf,
  ordersOf,
  rankingName,
  readDiscoverSearch,
  topListsOf,
} from "@/discover/search";
import { RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import { type Ranking, RankingSchema } from "@/gen/api/grooverr/v1/ranking_pb";

const ranking = (path: string, facts: Partial<Pick<Ranking, "entryType" | "periodDays">> = {}) =>
  create(RankingSchema, { path, displayName: "Popular packs", entryType: RankingEntry_Type.PACK, ...facts });
const typeName = ({ entryType }: Ranking) => RankingEntry_Type[entryType];
const week = ranking("indexers/b/rankings/week", { periodDays: 7 });
const random = ranking("indexers/a/rankings/random", { entryType: RankingEntry_Type.SONG });
const top = ranking("indexers/b/rankings/top", { entryType: RankingEntry_Type.SONG });
const rankings = [week, random, top];

test("without words and filters, all packs are there, also those of the library", () => {
  expect(filterOf("packs", {})).toBe("");
  expect(kindsOf({}, rankings)).toEqual(["events", "packs", "songs", "artists"]);
});

test("all filters are asked together, and words cannot leave their quotes", () => {
  expect(filterOf("packs", { q: 'a") || (', event: "events/e", missing: true }, week)).toBe(
    'search("a\\") || (") && in_ranking("indexers/b/rankings/week") && event == "events/e" && pack == null',
  );
  expect(filterOf("songs", { tag: "stream", site: "indexers/a", missing: true })).toBe(
    '"stream" in tags && "indexers/a" in indexers && song == null',
  );
});

test("a pack needs enough charts at the levels, one end is enough, and a song needs one", () => {
  expect(filterOf("packs", { min: 9, max: 11 })).toBe("chart_count(9, 11) >= 1");
  expect(filterOf("packs", { max: 4, type: "DANCE_DOUBLE" })).toBe(
    'chart_count("DANCE_DOUBLE", 0, 4) >= 1 && "DANCE_DOUBLE" in steps_types',
  );
  expect(filterOf("songs", { min: 9 })).toBe("min_level <= 99 && max_level >= 9 && !repeat");
});

test("a song that is in several packs is there once, but not if a filter or a top list can leave out the other pack", () => {
  expect(filterOf("songs", {})).toBe("!repeat");
  expect(filterOf("songs", { event: "events/e" })).toBe('event == "events/e"');
  expect(filterOf("songs", {}, top)).toBe('in_ranking("indexers/b/rankings/top")');
});

test("the last year counts to its end", () => {
  expect(filterOf("packs", { from: 2020, to: 2021 })).toBe(
    'publish_time >= timestamp("2020-01-01T00:00:00Z") && publish_time < timestamp("2022-01-01T00:00:00Z")',
  );
  expect(filterOf("events", { from: 2020, to: 2021 })).toBe("year >= 2020 && year <= 2021");
});

test("a filter that a kind cannot use hides the kind", () => {
  expect(kindsOf({ event: "events/e" }, rankings)).toEqual(["packs", "songs"]);
  expect(kindsOf({ size: "small" }, rankings)).toEqual(["packs"]);
  expect(kindsOf({ from: 2020 }, rankings)).toEqual(["events", "packs"]);
  expect(kindsOf({ list: top.path }, rankings)).toEqual(["songs"]);
});

test("step artists have their top list until somebody looks for something or takes it away", () => {
  const artists = ranking("indexers/a/rankings/artists", { entryType: RankingEntry_Type.STEP_ARTIST });
  const all = [...rankings, artists];
  expect(listOf({}, "artists", all)).toBe(artists);
  expect(listOf({}, "packs", all)).toBeUndefined();
  expect(listOf({}, "songs", all)).toBeUndefined();
  expect(listOf({ q: "a" }, "artists", all)).toBeUndefined();
  expect(listOf({ list: NO_LIST }, "artists", all)).toBeUndefined();
});

test("each label takes away only its own filter", () => {
  const names = { event: () => "Cup", artist: () => "Oda", site: () => "Step Harbor", list: () => "Top" };
  const search = { event: "events/e", min: 9, max: 11, site: "indexers/a" };
  expect(labelsOf(search, week, names)).toEqual([
    { text: "Cup", without: { event: undefined } },
    { text: "Level 9–11", without: { min: undefined, max: undefined } },
    { text: "On Step Harbor", without: { site: undefined } },
    { text: "Top", without: { list: NO_LIST } },
  ]);
  expect(leavesOutUnknown({ tag: "stream" })).toBe(true);
  expect(leavesOutUnknown({ event: "events/e" })).toBe(false);
});

test("the most played packs are first, or those of a top list as in the list", () => {
  expect(orderOf("packs", {}, undefined).orderBy).toBe("-weekly_play_count");
  expect(orderOf("packs", {}, week).value).toBe("list");
  expect(orderOf("packs", { order: "name" }, week).orderBy).toBe("display_name");
});

test("the most played songs are first, also with a filter, but for a top list and words", () => {
  expect(orderOf("songs", {}, undefined).orderBy).toBe("-weekly_play_count");
  expect(orderOf("songs", { min: 9, order: "newest" }, undefined).orderBy).toBe("-weekly_play_count");
  expect(orderOf("songs", { order: "artist" }, top).orderBy).toBe("artist");
  expect(orderOf("songs", {}, top).value).toBe("list");
  expect(ordersOf("songs", { q: "a" }, undefined).map(({ value }) => value)).toEqual([
    "match",
    "played",
    "name",
    "artist",
  ]);
});

test("top lists with the same name are there once, and the one that is on stays", () => {
  expect(topListsOf(rankings, undefined, typeName)).toEqual([
    { value: week.path, name: "PACK" },
    { value: top.path, name: "SONG" },
  ]);
  expect(topListsOf(rankings, random.path, typeName)[1]?.value).toBe(random.path);
});

test("an address with nonsense is an address without it", () => {
  expect(
    readDiscoverSearch({ q: "", show: "x", min: "x", max: -1, missing: "yes", pack: {}, from: "x", size: "x" }),
  ).toEqual({});
  const search = { show: "events", min: 0, missing: true, event: "events/e", from: 2020, size: "small" };
  expect(readDiscoverSearch({ ...search, q: 303 })).toEqual({ ...search, q: "303" });
});

test("a ranking says its time and its site", () => {
  expect(rankingName(week, "Step Harbor")).toBe("This week on Step Harbor");
  expect(rankingName(ranking("a", { periodDays: 30 }), "Step Harbor")).toBe("Last 30 days on Step Harbor");
  expect(rankingName(ranking("a"), "Step Harbor")).toBe("Popular packs on Step Harbor");
});
