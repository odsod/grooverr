import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { chartFilter, findPacks, readLibrarySearch, songFilter } from "@/library/search";

test("a search without words or levels finds all charts of the style", () => {
  expect(chartFilter({}, StepsType.DANCE_SINGLE)).toBe('steps_type == "DANCE_SINGLE"');
  expect(chartFilter({}, StepsType.DANCE_DOUBLE)).toBe('steps_type == "DANCE_DOUBLE"');
});

test("both levels must fit the same steps", () => {
  expect(chartFilter({ min: 7, max: 9 }, StepsType.DANCE_SINGLE)).toBe(
    'steps_type == "DANCE_SINGLE" && steps.exists(s, s.level >= 7 && s.level <= 9)',
  );
});

test("a text cannot leave its quotes", () => {
  expect(chartFilter({ q: 'a") || path != ("\\' }, StepsType.DANCE_SINGLE)).toBe(
    'steps_type == "DANCE_SINGLE" && search("a\\") || path != (\\"\\\\")',
  );
});

test("an address with nonsense is an address without it", () => {
  expect(readLibrarySearch({ q: "", min: "x", max: -1, chart: 7 })).toEqual({});
  expect(readLibrarySearch({ q: 303, min: 0, max: 12 })).toEqual({ q: "303", min: 0, max: 12 });
});

test("songs and charts take the same filters, and a song needs one level that fits", () => {
  const search = readLibrarySearch({ bpm: 180, length: "short", played: "no", heart: true, min: 9, show: "songs" });
  const shared = 'max_bpm >= 180.0 && length_seconds < 120 && !played_by("players/me") && favorited_by("players/me")';
  expect(chartFilter(search, StepsType.DANCE_SINGLE)).toBe(
    `steps_type == "DANCE_SINGLE" && ${shared} && steps.exists(s, s.level >= 9)`,
  );
  expect(songFilter(search, StepsType.DANCE_SINGLE)).toBe(
    `steps.exists(s, s.steps_type == "DANCE_SINGLE" && s.level >= 9) && ${shared}`,
  );
});

const pack = (displayName: string) => create(PackSchema, { path: `packs/${displayName}`, displayName });

test("a pack is found by words of its name and its series, without capitals and accents", () => {
  const groups = [
    { path: "series/s", name: "Pokémon", packs: [pack("Late Mix"), pack("Early Mix")] },
    { path: "", name: "No series", packs: [pack("Late Mix 2")] },
  ];
  const names = (q: string) => findPacks(groups, { q }).flatMap(({ packs }) => packs.map((each) => each.displayName));
  expect(names("late pokemon")).toEqual(["Late Mix"]);
  expect(names("MIX late")).toEqual(["Late Mix", "Late Mix 2"]);
  expect(names("no series")).toEqual([]);
});
