import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { Steps_Note_Type, Steps_NoteSchema } from "@/gen/api/grooverr/v1/steps_pb";
import { clapTimes } from "@/preview/clap";
import { density, directions, endOf, firstFrom } from "@/preview/notes";

const note = (startOffsetSeconds: number, more = {}) =>
  create(Steps_NoteSchema, { type: Steps_Note_Type.TAP, startOffsetSeconds, ...more });

test("the end is that of the last hold, also if a step comes after its start", () => {
  const hold = note(2, { type: Steps_Note_Type.HOLD, endOffsetSeconds: 9 });
  expect(endOf([note(-1), hold, note(3)])).toBe(9);
  expect(endOf([])).toBe(0);
});

test("the graph counts what a player steps on, inside the music", () => {
  const mine = note(6, { type: Steps_Note_Type.MINE });
  const notes = [note(-1), note(0), note(1), note(6), mine, note(6, { fake: true }), note(10)];
  expect(density(notes, 10, 2)).toEqual([1, 0.5]);
  expect(density([], 10, 2)).toEqual([0, 0]);
});

test("the first note from a time on is found, also before all and after all", () => {
  const notes = [note(-1), note(0), note(2), note(2), note(5)];
  expect([-9, 0, 1, 2, 5, 6].map((seconds) => firstFrom(notes, seconds))).toEqual([0, 1, 2, 2, 4, 5]);
});

test("a clap is for what a player steps on, once for a jump", () => {
  const mine = note(3, { type: Steps_Note_Type.MINE });
  expect(clapTimes([note(-1), note(0), note(2), note(2), mine, note(4, { fake: true }), note(5)])).toEqual([0, 2, 5]);
});

test("two pads have the same arrows twice, and an unknown pad has none", () => {
  expect(directions({ columnCount: 8 })).toEqual([90, 0, 180, -90, 90, 0, 180, -90]);
  expect(directions({ columnCount: 5 })[2]).toBeUndefined();
  expect(directions({ columnCount: 3 })).toEqual([undefined, undefined, undefined]);
});
