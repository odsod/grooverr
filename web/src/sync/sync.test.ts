import { expect, test } from "vitest";

import { change } from "@/api/message";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";
import { Sync } from "@/gen/api/grooverr/v1/sync_pb";

import { defaultTick, newOffset, notHeard } from "./choice";
import { madeUpSongs, songWith, songWithout } from "./made-up-songs";
import { moveText, offsetText, packSyncText, readOffset, syncText } from "./sync-words";

const right = songWith("Right", 0.4);
const early = songWith("Early", 9.1);
const unsure = songWith("Unsure", 7, 0.5);
const fixed = change(SongSchema, right, { corrected: true });

test("a song says it in words about the arrows", () => {
  expect(madeUpSongs.map(syncText)).toEqual([
    { text: "Arrows 9 ms early", note: "" },
    { text: "Arrows 14 ms late", note: "" },
    { text: "In sync", note: "" },
    { text: "Not sure", note: "maybe 7 ms early" },
    { text: "Not checked yet", note: "" },
    { text: "Cannot check", note: "has no music file" },
  ]);
  expect(syncText(fixed)).toEqual({ text: "In sync", note: "fixed" });
});

test.each([
  ["1 of 2 songs out of sync", true, [early, right], Sync.NULL_SYNC],
  ["1 of 2 songs checked", false, [right, songWithout("New")], Sync.SYNC_UNKNOWN],
  ["In sync, but 9 ms late in ITGmania", true, [right, right], Sync.SYNC_UNKNOWN],
  ["No problem found · 1 not sure", true, [right, unsure], Sync.ITG_SYNC],
  ["In sync", false, [right], Sync.NULL_SYNC],
  ["1 song fixed · 1 not sure · 1 cannot be checked", false, [fixed, unsure, songWithout("X", "No")], Sync.NULL_SYNC],
  ["1 cannot be checked", false, [songWithout("X", "No")], Sync.SYNC_UNKNOWN],
])("a pack says %s", (text, isToFix, songs, label) => {
  expect(packSyncText(songs, label)).toEqual({ text, isToFix });
});

test("an offset is read as people write it, to 1 ms", () => {
  expect(["−0.0124", "-0,012", " 1 ", "", "x", "-0.0001"].map(readOffset)).toEqual([
    -0.012,
    -0.012,
    1,
    undefined,
    undefined,
    0,
  ]);
  expect([-0.377, 0, -0.0001].map(offsetText)).toEqual(["−0.377", "0.000", "0.000"]);
});

test("a smaller offset moves the arrows later", () => {
  expect(moveText(0.009, -0.002)).toBe("Moves the arrows 11 ms later.");
  expect(moveText(-0.002, 0.009)).toBe("Moves the arrows 11 ms earlier.");
  expect(moveText(0.009, 0.009)).toBe("Does not move the arrows.");
});

test("each way to choose has its songs and offsets", () => {
  const late = songWith("Late", -14);
  const ticked = (choice: Parameters<typeof defaultTick>[1]) =>
    [right, early, unsure, late].map((song) => defaultTick(song, choice));
  expect(ticked("measured")).toEqual([false, true, false, true]);
  expect(ticked("itg")).toEqual([false, true, false, false]);
  expect(ticked("pack")).toEqual([false, false, false, false]);
  expect([newOffset(early, "measured"), newOffset(early, "itg")]).toEqual([-0.109, -0.109]);
  expect(newOffset(songWithout("New"), "measured")).toBe(-0.215);
});

test("the songs to listen to are those that are not right and not chosen", () => {
  expect(notHeard([right, early, unsure], (song) => song === early)).toEqual([unsure]);
  expect(notHeard([right, early], () => false)).toEqual([early]);
});
