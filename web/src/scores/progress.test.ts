import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { expect, test } from "vitest";

import { type Score, ScoreSchema } from "@/gen/api/grooverr/v1/score_pb";
import { byDay, findWins, sumUp, trendOf } from "@/scores/progress";

/** A play of one chart. Without `percent` it failed. */
function play(day: number, hour: number, percent?: number, musicRate = 1): Score {
  return create(ScoreSchema, {
    played: { case: "chart", value: "charts/a" },
    playTime: timestampFromDate(new Date(2026, 11, day, hour)),
    passed: percent !== undefined,
    scorePercent: percent ?? 40,
    musicRate,
  });
}

/** Written from the first play to the last, as they happened. The page has the last one first. */
function winsOf(...scores: Score[]) {
  return findWins(scores.toReversed()).toReversed();
}

test("a first pass needs a failed play before it, and a best needs a pass", () => {
  const plays = winsOf(play(1, 10), play(1, 11), play(1, 12, 70), play(1, 13, 72.5), play(1, 14, 72.5), play(1, 15));
  expect(plays.map(({ win }) => win)).toEqual([
    undefined,
    undefined,
    { type: "first pass" },
    { type: "best", by: 2.5 },
    undefined,
    undefined,
  ]);
  expect(sumUp(plays)).toBe("3 of 6 passed · 1 first pass · 1 new best");
});

test("a chart that is passed at once is no win, and another speed is another task", () => {
  const plays = winsOf(play(1, 10, 80), play(1, 11, 90, 1.5));
  expect(plays.map(({ win }) => win)).toEqual([undefined, undefined]);
  expect(sumUp(plays)).toBe("2 of 2 passed");
});

test("a day begins at midnight where the person is", () => {
  const days = byDay(findWins([play(2, 23), play(2, 0), play(1, 23)]));
  expect(days.map(({ day, plays }) => [day, plays.length])).toEqual([
    ["2026-12-02", 2],
    ["2026-12-01", 1],
  ]);
});

test("the trend has the middle score of each day with a pass", () => {
  const scores = [play(4, 12, 90), play(4, 11, 70), play(3, 10), play(2, 12, 60), play(2, 11, 95), play(2, 10, 80)];
  expect(trendOf(byDay(findWins(scores)))).toEqual([
    { day: "2026-12-02", percent: 80 },
    { day: "2026-12-04", percent: 80 },
  ]);
});
