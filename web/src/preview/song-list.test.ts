import { expect, test } from "vitest";

import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { type ListedSong, placeBeside, placeIn, previewOf } from "@/preview/song-list";

const listed = (song: string, ...charts: [chart: string, difficulty: Difficulty][]): ListedSong => ({
  song,
  charts: charts.map(([chart, difficulty]) => ({ chart, difficulty })),
});
const a = listed("a", ["a-easy", Difficulty.EASY], ["a-hard", Difficulty.HARD]);
const b = listed("b", ["b-easy", Difficulty.EASY]);

test("a song that is twice in a list keeps its place", () => {
  const songs = [a, b, a];
  expect(placeIn(songs, { song: "a" })).toBe(0);
  expect(placeIn(songs, { song: "a", chart: "a-hard" }, 2)).toBe(2);
  // The list has changed since then.
  expect(placeIn(songs, { song: "b" }, 2)).toBe(1);
  expect(placeIn(songs, { song: "c" }, 2)).toBe(-1);
});

test("a chart is found by its steps, also if another pack has them too", () => {
  expect(placeIn([a, b], { song: "other pack", chart: "b-easy" })).toBe(1);
  // Steps that the list leaves out, such as doubles.
  expect(placeIn([a, b], { song: "b", chart: "b-double" })).toBe(1);
});

test("go to another song, and stop at both ends", () => {
  const charts = [a, a, b, b];
  expect(placeBeside(charts, 0, 1)).toBe(2);
  expect(placeBeside(charts, 3, -1)).toBe(1);
  expect(placeBeside(charts, 2, 1)).toBeUndefined();
  expect(placeBeside(charts, 1, -1)).toBeUndefined();
  expect(placeBeside(charts, -1, 1)).toBeUndefined();
});

test("the next song keeps the difficulty, or else plays its lowest level", () => {
  expect(previewOf(a, Difficulty.HARD)).toEqual({ song: "a", chart: "a-hard", difficulty: Difficulty.HARD });
  expect(previewOf(b, Difficulty.HARD)).toEqual({ song: "b", chart: "b-easy", difficulty: Difficulty.EASY });
  expect(previewOf(listed("release"), Difficulty.HARD)).toEqual({ song: "release" });
});
