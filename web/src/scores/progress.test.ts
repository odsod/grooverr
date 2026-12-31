import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { expect, test } from "vitest";

import { type Score, ScoreSchema } from "@/gen/api/grooverr/v1/score_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { byDay, findWins, sumUp, trendsOf } from "@/scores/progress";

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

/** A play of a chart of its own, as somebody plays who looks for new songs. */
function playAt(
  level: number,
  day: number,
  percent?: number,
  stepsType = StepsType.DANCE_DOUBLE,
  musicRate = 1,
): Score {
  const score = play(day, 12, percent, musicRate);
  return Object.assign(score, { level, stepsType, played: { case: "chart", value: `charts/${level}-${day}` } });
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

test("a new level is the first pass above all levels before, apart for singles and doubles", () => {
  const plays = winsOf(
    playAt(9, 1, 80, StepsType.DANCE_SINGLE),
    playAt(4, 1, 60),
    playAt(6, 2),
    playAt(6, 3, 70, StepsType.DANCE_DOUBLE, 0.8),
    playAt(6, 4, 70),
    playAt(5, 5, 75),
    playAt(6, 6, 75),
  );
  expect(plays.map(({ win }) => win)).toEqual([
    undefined,
    undefined,
    undefined,
    undefined,
    { type: "new level", level: 6 },
    undefined,
    undefined,
  ]);
  expect(sumUp(plays)).toBe("6 of 7 passed · 1 new level");
});

test("each level has a trend with the middle score of each day with a pass", () => {
  const scores = [
    playAt(6, 5, 90),
    playAt(5, 4, 90),
    playAt(5, 4, 70),
    playAt(5, 3),
    playAt(5, 2, 60),
    playAt(5, 2, 95),
    playAt(5, 2, 80),
    playAt(9, 2, 99, StepsType.DANCE_SINGLE),
  ];
  expect(trendsOf(findWins(scores), StepsType.DANCE_DOUBLE)).toEqual([
    {
      level: 5,
      points: [
        { day: "2026-12-02", percent: 80, isNewLevel: false },
        { day: "2026-12-04", percent: 80, isNewLevel: false },
      ],
    },
    { level: 6, points: [{ day: "2026-12-05", percent: 90, isNewLevel: true }] },
  ]);
});
