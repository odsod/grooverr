import { expect, test } from "vitest";

import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { difficultiesIn, type Level, levelNear, levelWithin } from "@/selection/lines";

const { BEGINNER, EASY, MEDIUM, HARD, CHALLENGE, EDIT } = Difficulty;
const levels = (...all: [Difficulty, number][]): Level[] =>
  all.map(([difficulty, level]) => ({ chart: `charts/${difficulty}-${level}`, difficulty, level }));
const line = (...all: [Difficulty, number][]) => ({ id: "", song: "", name: "", artist: "", levels: levels(...all) });

test("a song without the difficulty gives the next easier one, or else its easiest", () => {
  const song = levels([EASY, 4], [MEDIUM, 6], [CHALLENGE, 12]);
  expect(levelNear(song, MEDIUM)?.level).toBe(6);
  expect(levelNear(song, HARD)?.level).toBe(6);
  expect(levelNear(song, BEGINNER)?.level).toBe(4);
  expect(levelNear([], HARD)).toBeUndefined();
});

test("an edit is only taken if there is nothing else", () => {
  expect(levelNear(levels([EDIT, 2], [HARD, 9]), CHALLENGE)?.level).toBe(9);
  expect(levelNear(levels([EDIT, 2]), HARD)?.level).toBe(2);
});

test("a filter of levels comes before the difficulty", () => {
  const song = levels([EASY, 4], [MEDIUM, 7], [HARD, 10]);
  expect(levelWithin(song, HARD, { min: 6, max: 8 })?.level).toBe(7);
  expect(levelWithin(song, EASY, { min: 6 })?.level).toBe(7);
  expect(levelWithin(song, HARD, { min: 11 })?.level).toBe(10);
  expect(levelWithin(song, HARD, {})?.level).toBe(10);
});

test("only the difficulties that a song has can be chosen for all", () => {
  expect(difficultiesIn([line([HARD, 9], [EDIT, 11]), line([EASY, 3], [HARD, 8])])).toEqual([EASY, HARD]);
});
