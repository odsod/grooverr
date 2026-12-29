import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { planCourse } from "@/courses/plan";
import { ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";
import type { SongWithCharts } from "@/songs/songs";

/** A song with an easy, a medium and a hard chart. */
function song(path: string, ...levels: [number, number, number]): SongWithCharts {
  const slots = [Difficulty.EASY, Difficulty.MEDIUM, Difficulty.HARD];
  const charts = levels.map((level, index) =>
    create(ChartSchema, { steps: [{ song: path, level, difficulty: slots[index] ?? Difficulty.EDIT }] }),
  );
  return { song: create(SongSchema, { path }), charts };
}

const songs = ["a", "b", "c", "d", "e", "f"].map((path) => song(path, 6, 7, 8));

test("a gentle course starts and ends easier, and no song comes twice", () => {
  const { EASY, MEDIUM, HARD } = Difficulty;
  const stages = planCourse(songs, { level: 8, count: 5, isGentle: true });
  expect(stages.map(({ difficulty }) => difficulty)).toEqual([EASY, MEDIUM, HARD, HARD, EASY]);
  expect(new Set(stages.map((stage) => stage.song)).size).toBe(5);
});

test("a course is shorter if the list has too few songs, and never has an edit", () => {
  expect(planCourse(songs, { level: 8, count: 20, isGentle: false })).toHaveLength(6);
  expect(planCourse(songs, { level: 12, count: 3, isGentle: true })).toEqual([]);
  const edit = create(ChartSchema, { steps: [{ song: "x", level: 8, difficulty: Difficulty.EDIT }] });
  const withEdit = [{ song: create(SongSchema, { path: "x" }), charts: [edit] }];
  expect(planCourse(withEdit, { level: 8, count: 3, isGentle: false })).toEqual([]);
});
