import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { Steps_Note_Type, Steps_NoteSchema } from "@/gen/api/grooverr/v1/steps_pb";
import { density, directions, endOf } from "@/preview/notes";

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

test("two pads have the same arrows twice, and an unknown pad has none", () => {
  expect(directions({ columnCount: 8 })).toEqual([90, 0, 180, -90, 90, 0, 180, -90]);
  expect(directions({ columnCount: 5 })[2]).toBeUndefined();
  expect(directions({ columnCount: 3 })).toEqual([undefined, undefined, undefined]);
});
