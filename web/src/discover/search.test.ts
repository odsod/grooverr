import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { packFilter, rankingName, readDiscoverSearch, songFilter, usualOrder, wordFilter } from "@/discover/search";
import { RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import { type Ranking, RankingSchema } from "@/gen/api/grooverr/v1/ranking_pb";

test("without a choice, the packs are those that the library lacks", () => {
  expect(packFilter({})).toBe("pack == null");
  expect(packFilter({ all: true })).toBe("");
});

test("a pack needs enough charts at the levels, and one end is enough", () => {
  expect(packFilter({ all: true, min: 9, max: 11 })).toBe("chart_count(9, 11) >= 10");
  expect(packFilter({ all: true, min: 9 })).toBe("chart_count(9, 99) >= 10");
  expect(packFilter({ all: true, max: 4 })).toBe("chart_count(0, 4) >= 10");
});

test("all filters are asked together", () => {
  expect(packFilter({ site: "indexers/a", tag: "stream", min: 9, max: 9 }, "indexers/b/rankings/week")).toBe(
    'in_ranking("indexers/b/rankings/week") && pack == null && "indexers/a" in indexers && chart_count(9, 9) >= 10 && "stream" in tags',
  );
  expect(songFilter("indexers/b/rankings/top", undefined)).toBe(
    'in_ranking("indexers/b/rankings/top") && song == null',
  );
});

test("words also find what the library has, and cannot leave their quotes", () => {
  expect(wordFilter('a") || (', "indexers/a")).toBe('search("a\\") || (") && "indexers/a" in indexers');
});

test("an address with nonsense is an address without it", () => {
  expect(readDiscoverSearch({ q: "", view: "x", min: "x", max: -1, all: "yes", pack: {} })).toEqual({});
  expect(readDiscoverSearch({ q: 303, view: "events", min: 0, all: true, event: "events/e" })).toEqual({
    q: "303",
    view: "events",
    min: 0,
    all: true,
    event: "events/e",
  });
});

const ranking = (path: string, facts: Partial<Pick<Ranking, "entryType" | "periodDays">> = {}) =>
  create(RankingSchema, { path, displayName: "Popular packs", entryType: RankingEntry_Type.PACK, ...facts });

test("the usual order is the first ranking of packs with a period, or else the newest", () => {
  const songs = ranking("songs", { entryType: RankingEntry_Type.SONG, periodDays: 7 });
  expect(usualOrder([ranking("all"), songs, ranking("week", { periodDays: 7 }), ranking("month")])).toBe("week");
  expect(usualOrder([ranking("all"), songs])).toBe("newest");
});

test("a ranking says its time and its site", () => {
  expect(rankingName(ranking("a", { periodDays: 7 }), "Step Harbor")).toBe("This week on Step Harbor");
  expect(rankingName(ranking("a", { periodDays: 30 }), "Step Harbor")).toBe("Last 30 days on Step Harbor");
  expect(rankingName(ranking("a"), "Step Harbor")).toBe("Popular packs on Step Harbor");
});
