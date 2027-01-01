import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";
import { bySong, chartFurther } from "@/songs/songs";

const song = (id: string) => create(SongSchema, { path: `packs/p/songs/${id}` });
const chart = (id: string, ...steps: [song: string, difficulty: Difficulty, level: number][]) =>
  create(ChartSchema, {
    path: `charts/${id}`,
    steps: steps.map(([of, difficulty, level]) => ({ song: song(of).path, difficulty, level })),
  });

const songs = bySong(
  [song("a"), song("b"), song("c")],
  [
    chart("a-hard", ["a", Difficulty.HARD, 9]),
    chart("a-easy", ["a", Difficulty.EASY, 3]),
    // The same steps are in two songs, with another level.
    chart("both", ["a", Difficulty.MEDIUM, 6], ["b", Difficulty.HARD, 8]),
    chart("b-easy", ["b", Difficulty.EASY, 4]),
    chart("other", ["not-here", Difficulty.EASY, 1]),
  ],
);

test("each song has its own charts, from the lowest level that it says", () => {
  expect(songs.map(({ charts }) => charts.map(({ path }) => path))).toEqual([
    ["charts/a-easy", "charts/both", "charts/a-hard"],
    ["charts/b-easy", "charts/both"],
    [],
  ]);
});

test("the next song keeps the difficulty, or else opens its lowest level", () => {
  const two = songs.slice(0, 2);
  expect(chartFurther(two, {}, 1)?.chart).toBe("charts/a-easy");
  expect(chartFurther(two, { chart: "charts/a-hard" }, 1)?.chart).toBe("charts/both");
  expect(chartFurther(two, { chart: "charts/b-easy" }, -1)?.chart).toBe("charts/a-easy");
  expect(chartFurther(two, { chart: "charts/b-easy" }, 10)?.chart).toBe("charts/b-easy");
  expect(chartFurther([], {}, 1)).toBeUndefined();
});
