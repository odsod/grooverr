import { create, isFieldSet } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { atDifficulty, sumUp, toItems, toRows } from "@/courses/stages";
import { ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { Course_EntrySchema, CourseSchema } from "@/gen/api/grooverr/v1/course_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

const song = { case: "song" as const, value: "packs/a/songs/b" };
const chart = create(ChartSchema, {
  path: "charts/x",
  lengthSeconds: 90,
  steps: [{ song: song.value, difficulty: Difficulty.HARD, level: 8 }],
});
const byDifficulty = create(Course_EntrySchema, { pick: song, displayName: "B", difficulty: Difficulty.HARD });
const byLevels = create(Course_EntrySchema, { pick: song, displayName: "B", minLevel: 7, maxLevel: 9 });
const rule = create(Course_EntrySchema, { pick: { case: "rule", value: "*" }, minLevel: 5, maxLevel: 6 });

test("an entry finds its chart by the difficulty or by the levels", () => {
  const easy = create(Course_EntrySchema, { pick: song, displayName: "B", difficulty: Difficulty.EASY });
  const rows = toRows([byDifficulty, byLevels, easy], [chart]);
  expect(rows.map((row) => row.chart?.path)).toEqual(["charts/x", "charts/x", undefined]);
  expect(rows[2]?.about).toBe("Not in this style");
});

test("the sum says what it cannot know", () => {
  const entries = [byDifficulty, byDifficulty, rule];
  expect(sumUp(create(CourseSchema, { lifeCount: 3, entries }), toRows(entries, [chart]))).toBe(
    "3 songs · 3 min + 1 surprise · 3 lives",
  );
});

test("a song that is there twice has two IDs", () => {
  const entries = [byDifficulty, byLevels];
  expect(new Set(toItems(entries, toRows(entries, [chart])).map(({ id }) => id)).size).toBe(2);
});

test("a difficulty takes the place of the levels", () => {
  const next = atDifficulty(byLevels, Difficulty.EASY);
  expect(next.difficulty).toBe(Difficulty.EASY);
  expect(isFieldSet(next, Course_EntrySchema.field.minLevel)).toBe(false);
  expect(isFieldSet(next, Course_EntrySchema.field.maxLevel)).toBe(false);
});
