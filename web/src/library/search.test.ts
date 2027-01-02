import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { chartFilter, findPacks, labelsOf, readLibrarySearch, songFilter } from "@/library/search";

/** What an address finds in singles. */
function find(search: Record<string, unknown>): string {
  return songFilter(readLibrarySearch(search), StepsType.DANCE_SINGLE);
}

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

test("only songs have a sync", () => {
  const search = readLibrarySearch({ sync: "out" });
  expect(songFilter(search, StepsType.DANCE_SINGLE)).toBe(
    'steps.exists(s, s.steps_type == "DANCE_SINGLE") && sync_measurement.state == "OUT_OF_SYNC"',
  );
  expect(chartFilter(search, StepsType.DANCE_SINGLE)).toBe("false");
  expect(labelsOf(search, String)).toEqual([{ text: "Out of sync", without: { sync: undefined } }]);
});

test("the format and the bitrate of the music are two filters, and only songs have them", () => {
  // The router reads `?bitrate=256` as a number.
  const search = readLibrarySearch({ format: "mp3", bitrate: 256 });
  expect(songFilter(search, StepsType.DANCE_SINGLE)).toBe(
    'steps.exists(s, s.steps_type == "DANCE_SINGLE") && audio_format == "MP3" && audio_bitrate_kbps >= 256',
  );
  expect(chartFilter(search, StepsType.DANCE_SINGLE)).toBe("false");
  expect(labelsOf(search, String)).toEqual([
    { text: "MP3", without: { format: undefined } },
    { text: "256 kbit/s and up", without: { bitrate: undefined } },
  ]);
});

test("a song with a simfile that nobody reads has no steps, so no style is asked for", () => {
  expect(find({ simfile: "sm" })).toBe('steps.exists(s, s.steps_type == "DANCE_SINGLE") && simfile_format == "SM"');
  expect(find({ simfile: "dwi" })).toBe('simfile_format == "DWI"');
  expect(find({ simfile: "dwi", min: 9 })).toBe('steps.exists(s, s.level >= 9) && simfile_format == "DWI"');
  expect(chartFilter({ simfile: "dwi" }, StepsType.DANCE_SINGLE)).toBe("false");
  expect(labelsOf({ simfile: "dwi" }, String)).toEqual([{ text: "DWI", without: { simfile: undefined } }]);
});

test("an 11 plays like 11.0 to 11.9, and doubles have no such number", () => {
  const search = readLibrarySearch({ likeMin: 11, likeMax: "12" });
  expect(chartFilter(search, StepsType.DANCE_SINGLE)).toBe(
    'steps_type == "DANCE_SINGLE" && stats.movement_rating >= 11.0 && stats.movement_rating < 13.0',
  );
  expect(songFilter(search, StepsType.DANCE_SINGLE)).toBe(
    'steps.exists(s, s.steps_type == "DANCE_SINGLE" && s.stats.movement_rating >= 11.0 && s.stats.movement_rating < 13.0)',
  );
  expect(chartFilter(search, StepsType.DANCE_DOUBLE)).toBe('steps_type == "DANCE_DOUBLE"');
});

test("songs and charts are looked for in the packs of an event or a tag", () => {
  const search = { min: 9, event: "events/e", packs: ["packs/a", "packs/b"] };
  expect(songFilter(search, StepsType.DANCE_SINGLE)).toBe(
    'steps.exists(s, s.steps_type == "DANCE_SINGLE" && s.level >= 9) && pack in ["packs/a", "packs/b"]',
  );
  expect(chartFilter(search, StepsType.DANCE_SINGLE)).toBe(
    'steps_type == "DANCE_SINGLE" && steps.exists(s, s.level >= 9 && (s.song.startsWith("packs/a/") || s.song.startsWith("packs/b/")))',
  );
});

test("no chart is in no pack", () => {
  expect(chartFilter({ min: 9, packs: [] }, StepsType.DANCE_SINGLE)).toBe("false");
});

const pack = (displayName: string, facts: { event?: string; tags?: string[] } = {}) =>
  create(PackSchema, { path: `packs/${displayName}`, displayName, ...facts });

test("a pack is found by its event and its tag", () => {
  const packs = [
    pack("One", { event: "events/e", tags: ["stream"] }),
    pack("Two", { event: "events/e" }),
    pack("Three"),
  ];
  const names = (search: object) =>
    findPacks([{ path: "", name: "No series", packs }], search).flatMap((group) =>
      group.packs.map((each) => each.displayName),
    );
  expect(names({ event: "events/e" })).toEqual(["One", "Two"]);
  expect(names({ event: "events/e", tag: "stream" })).toEqual(["One"]);
  expect(names({ event: "events/e", q: "two" })).toEqual(["Two"]);
});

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
