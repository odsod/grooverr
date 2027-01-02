import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { copiesOf, nearestChart } from "@/charts/copies";
import { ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { Song_AudioFormat as AudioFormat, type Song } from "@/gen/api/grooverr/v1/song_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { songWith } from "@/sync/made-up-songs";

const { EASY, HARD, CHALLENGE } = Difficulty;
const { DANCE_SINGLE, DANCE_DOUBLE } = StepsType;

const open = songWith("Open", 9);
const copy = songWith("Copy", 9);

function chart(id: string, stepsType: StepsType, ...steps: [Song, Difficulty, number][]) {
  const all = steps.map(([song, difficulty, level]) => ({ song: song.path, difficulty, level }));
  return create(ChartSchema, { path: `charts/${id}`, stepsType, steps: all });
}

const hard = chart("hard", DANCE_SINGLE, [open, HARD, 9], [copy, HARD, 9]);
const compare = (song: Song, charts: Parameters<typeof copiesOf>[2]) => {
  const [first] = copiesOf(open, [song], charts, DANCE_SINGLE);
  if (!first) throw new Error("there is no copy");
  return { text: first.text, levels: first.levels.map(({ level, isSame }) => [level, isSame]) };
};

test("a copy with the same charts, sync and music is the same", () => {
  expect(compare(copy, [hard])).toEqual({ text: "Same as this one", levels: [[9, true]] });
});

test("a level is the same only with the same steps, number and slot", () => {
  const more = chart("more", DANCE_SINGLE, [copy, CHALLENGE, 12]);
  expect(compare(copy, [hard, more])).toEqual({
    text: "",
    levels: [
      [9, true],
      [12, false],
    ],
  });
  const renumbered = chart("hard", DANCE_SINGLE, [open, HARD, 9], [copy, HARD, 10]);
  expect(compare(copy, [renumbered])).toEqual({ text: "", levels: [[10, false]] });
});

test("a copy without one of the charts is not the same, also if it is of another kind", () => {
  const easy = chart("easy", DANCE_SINGLE, [open, EASY, 3]);
  expect(compare(copy, [hard, easy])).toEqual({ text: "", levels: [[9, true]] });
  const doubles = chart("doubles", DANCE_DOUBLE, [open, HARD, 9]);
  expect(compare(copy, [hard, doubles])).toEqual({ text: "", levels: [[9, true]] });
});

test("another sync and other music are named", () => {
  const other = { ...songWith("Copy", 0), audioFormat: AudioFormat.MP3, audioBitrateKbps: 128 };
  expect(compare(other, [hard]).text).toBe("In sync · MP3 128 kbit/s");
});

test("a copy opens at the same chart, or else at the nearest level of the same kind", () => {
  const easy = chart("easy", DANCE_SINGLE, [copy, EASY, 3]);
  const twelve = chart("twelve", DANCE_SINGLE, [copy, CHALLENGE, 12]);
  const doubles = chart("doubles", DANCE_DOUBLE, [copy, HARD, 9]);
  const nearest = (...charts: (typeof hard)[]) => nearestChart({ song: copy, charts }, hard)?.path;
  expect(nearest(easy, twelve, hard)).toBe("charts/hard");
  expect(nearest(doubles, easy, twelve)).toBe("charts/twelve");
  expect(nearest(doubles)).toBe("charts/doubles");
});
