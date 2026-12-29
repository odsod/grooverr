import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { ofEntry, ofEvent, ofRelease, siteOf, size } from "@/discover/offer";
import { RankingEntrySchema } from "@/gen/api/grooverr/v1/ranking_entry_pb";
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

const chart = (packDisplayName: string, ...releases: string[]) =>
  create(RankingEntrySchema, { displayName: "A song", packDisplayName, releases });

test("the charts of an event give their packs, the one with the most charts first", () => {
  const entries = [chart("Small", "a/1"), chart("Large", "a/2", "b/2"), chart("Large", "a/2", "b/2"), chart("Gone")];
  expect(ofEvent(entries)).toMatchObject([
    { name: "Large", releases: ["a/2", "b/2"], about: "2 charts of the event" },
    { name: "Small", releases: ["a/1"], about: "1 chart of the event" },
  ]);
});

test("releases and rankings say their site", () => {
  expect(siteOf("indexers/a/releases/pack-1")).toBe("indexers/a");
  expect(siteOf("indexers/b/rankings/popular-packs")).toBe("indexers/b");
});

test("a size has the unit that fits", () => {
  expect([1n, 45_000_000n, 1_250_000_000n].map(size)).toEqual(["less than 1 MB", "45 MB", "1.3 GB"]);
});
