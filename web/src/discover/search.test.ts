import { expect, test } from "vitest";

import {
  filterOf,
  kindsOf,
  labelsOf,
  leavesOutUnknown,
  numbersOf,
  orderOf,
  ordersOf,
  readDiscoverSearch,
} from "@/discover/search";

const ARROWCLOUD = "indexers/arrowcloud";
const values = (off: string[]) => ordersOf("packs", {}, off).map(({ value }) => value);
const shown = (order: string, off: string[] = []) => numbersOf(orderOf("packs", { order }, off), off);

test("without words and filters, all packs are there, also those of the library", () => {
  expect(filterOf("packs", {})).toBe("");
  expect(kindsOf({})).toEqual(["events", "packs", "songs", "artists"]);
});

test("all filters are asked together, and words cannot leave their quotes", () => {
  expect(filterOf("packs", { q: 'a") || (', event: "events/e", missing: true })).toBe(
    'search("a\\") || (") && event == "events/e" && pack == null',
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

test("a song that is in several packs is there once, but not if a filter can leave out the other pack", () => {
  expect(filterOf("songs", {})).toBe("!repeat");
  expect(filterOf("songs", { event: "events/e" })).toBe('event == "events/e"');
});

test("the last year counts to its end", () => {
  expect(filterOf("packs", { from: 2020, to: 2021 })).toBe(
    'publish_time >= timestamp("2020-01-01T00:00:00Z") && publish_time < timestamp("2022-01-01T00:00:00Z")',
  );
  expect(filterOf("events", { from: 2020, to: 2021 })).toBe("year >= 2020 && year <= 2021");
});

test("a filter that a kind cannot use hides the kind", () => {
  expect(kindsOf({ event: "events/e" })).toEqual(["packs", "songs"]);
  expect(kindsOf({ size: "small" })).toEqual(["packs"]);
  expect(kindsOf({ from: 2020 })).toEqual(["events", "packs"]);
});

test("each label takes away only its own filter", () => {
  const names = { event: () => "Cup", artist: () => "Oda", site: () => "Step Harbor" };
  const search = { event: "events/e", min: 9, max: 11, site: "indexers/a" };
  expect(labelsOf(search, names)).toEqual([
    { text: "Cup", without: { event: undefined } },
    { text: "Level 9–11", without: { min: undefined, max: undefined } },
    { text: "On Step Harbor", without: { site: undefined } },
  ]);
  expect(leavesOutUnknown({ tag: "stream" })).toBe(true);
  expect(leavesOutUnknown({ event: "events/e" })).toBe(false);
});

test("the most played are first, and words order songs by how well they fit", () => {
  expect(orderOf("packs", {}, []).orderBy).toBe("-arrowcloud_weekly_play_count");
  expect(orderOf("packs", { order: "name" }, []).orderBy).toBe("display_name");
  expect(orderOf("artists", { order: "score" }, []).orderBy).toBe("-itgcontent_score");
  // An order that the kind does not have.
  expect(orderOf("songs", { min: 9, order: "newest" }, []).orderBy).toBe("-arrowcloud_weekly_play_count");
  expect(ordersOf("songs", { q: "a" }, []).map(({ value }) => value)).toEqual(["match", "played", "name", "artist"]);
});

test("nobody can sort by the number of a site that is off", () => {
  expect(values([])).toEqual(["played", "players", "popularity", "etterna", "newest", "name", "songs"]);
  expect(values([ARROWCLOUD])).toEqual(["etterna", "newest", "name", "songs"]);
  expect(orderOf("packs", { order: "players" }, [ARROWCLOUD]).value).toBe("etterna");
  expect(orderOf("artists", {}, [ARROWCLOUD, "indexers/itgcontent"]).value).toBe("packs");
});

test("a list of packs shows the number that it is sorted by", () => {
  expect(shown("played")).toEqual(["plays", "players"]);
  expect(shown("players")).toEqual(["players", "plays"]);
  expect(shown("etterna")).toEqual(["etternaPlays", "plays"]);
  expect(shown("name")).toEqual(["plays", "players"]);
  // A site that is off has no numbers to show.
  expect(shown("name", [ARROWCLOUD])).toEqual(["etternaPlays"]);
  expect(shown("name", [ARROWCLOUD, "indexers/etterna-online"])).toEqual([]);
});

test("an address with nonsense is an address without it", () => {
  expect(
    readDiscoverSearch({ q: "", show: "x", min: "x", max: -1, missing: "yes", pack: {}, from: "x", size: "x" }),
  ).toEqual({});
  const search = { show: "events", min: 0, missing: true, event: "events/e", from: 2020, size: "small" };
  expect(readDiscoverSearch({ ...search, q: 303 })).toEqual({ ...search, q: "303" });
});
