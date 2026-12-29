import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import {
  type Playlist_Section,
  Playlist_Section_EntrySchema,
  Playlist_SectionSchema,
} from "@/gen/api/grooverr/v1/playlist_pb";
import { toLines, toSections } from "@/playlists/lines";

function section(displayName: string, ...songs: string[]): Playlist_Section {
  return create(Playlist_SectionSchema, {
    displayName,
    entries: songs.map((value) => create(Playlist_Section_EntrySchema, { line: { case: "song", value } })),
  });
}

test("sections stay the same as lines and back", () => {
  for (const sections of [
    [],
    [section("", "a", "b")],
    [section("", "a"), section("Hard", "b"), section("Empty")],
    [section("Easy", "a"), section("Hard", "b")],
  ]) {
    expect(toSections(toLines(sections))).toEqual(sections);
  }
});

test("a song that moves past a heading is in the other section", () => {
  const [easy, a, hard, b] = toLines([section("Easy", "a"), section("Hard", "b")]);
  if (!easy || !a || !hard || !b) throw new Error("a line is missing");
  expect(toSections([a, easy, hard, b])).toEqual([section("", "a"), section("Easy"), section("Hard", "b")]);
});

test("each line has its own id, also if a song is there twice", () => {
  const ids = toLines([section("Same", "a", "a"), section("Same", "a")]).map((line) => line.id);
  expect(new Set(ids).size).toBe(5);
});
