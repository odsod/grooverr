import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { ofEntry, ofRelease, siteOf, size } from "@/discover/offer";
import { RankingEntry_Type, RankingEntrySchema } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import { ReleaseSchema } from "@/gen/api/grooverr/v1/release_pb";

test("a song is in the library only if the song is, and not if its pack is", () => {
  const packRelease = "indexers/a/releases/pack-1";
  const song = create(ReleaseSchema, { path: "indexers/a/releases/song-1", packRelease, pack: "packs/x" });
  expect(ofRelease(song).pack).toBe("");
  expect(ofRelease(create(ReleaseSchema, { ...song, song: "packs/x/songs/y" })).pack).toBe("packs/x");
});

test("a line of a ranking without files is no offer", () => {
  expect(ofEntry(create(RankingEntrySchema, { displayName: "Gone" }))).toBeUndefined();
  const releases = ["indexers/a/releases/1", "indexers/b/releases/2"];
  expect(ofEntry(create(RankingEntrySchema, { displayName: "Here", releases, songCount: 1 }))).toMatchObject({
    releases,
    about: "1 song",
  });
});

test("a song of a ranking shows its artist, pack and downloads", () => {
  const entry = create(RankingEntrySchema, {
    type: RankingEntry_Type.SONG,
    displayName: "Top Song",
    artist: "Bob",
    packDisplayName: "Pack One",
    score: 1200,
    releases: ["indexers/a/releases/song-1"],
  });
  expect(ofEntry(entry)).toMatchObject({
    name: "Top Song",
    releases: ["indexers/a/releases/song-1"],
    about: "Bob · Pack One · 1,200 downloads",
  });
  expect(ofEntry(create(RankingEntrySchema, { displayName: "Gone" }))).toBeUndefined();
});

test("a pack shows the numbers of its week, or the plays of its site", () => {
  const weekly = create(RankingEntrySchema, {
    type: RankingEntry_Type.PACK,
    displayName: "Pack One",
    songCount: 12,
    score: 6433.24,
    releases: ["indexers/a/releases/pack-1"],
    weeklyPlayCounts: [18, 25, 33, 41, 55, 72, 88, 110, 145, 210, 304, 905],
    weeklyPlayerCounts: [9, 12, 15, 18, 24, 31, 38, 47, 58, 72, 89, 129],
  });
  expect(ofEntry(weekly)).toMatchObject({
    about: "12 songs · 905 plays and 129 players this week",
    aboutShort: "905 plays this week",
    score: 6433.24,
    weeklyPlayerCounts: [9, 12, 15, 18, 24, 31, 38, 47, 58, 72, 89, 129],
  });
  const own = create(RankingEntrySchema, {
    type: RankingEntry_Type.PACK,
    displayName: "Keyboard Pack",
    playCount: 102777,
    releases: ["indexers/a/releases/pack-2"],
  });
  expect(ofEntry(own)).toMatchObject({ about: "102,777 plays", aboutShort: "102,777 plays" });
});

test("releases and rankings say their site", () => {
  expect(siteOf("indexers/a/releases/pack-1")).toBe("indexers/a");
  expect(siteOf("indexers/b/rankings/popular-packs")).toBe("indexers/b");
});

test("a size has the unit that fits", () => {
  expect([1n, 45_000_000n, 1_250_000_000n].map(size)).toEqual(["less than 1 MB", "45 MB", "1.3 GB"]);
});
