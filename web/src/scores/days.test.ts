import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { expect, test } from "vitest";

import { ScoreSchema } from "@/gen/api/grooverr/v1/score_pb";
import { byDay } from "@/scores/days";

function at(day: number, hour: number) {
  return create(ScoreSchema, { playTime: timestampFromDate(new Date(2026, 11, day, hour)) });
}

test("a day begins at midnight where the person is", () => {
  const [late, early, before] = [at(2, 23), at(2, 0), at(1, 23)];
  expect(byDay([late, early, before])).toEqual([
    { day: "2026-12-02", scores: [late, early] },
    { day: "2026-12-01", scores: [before] },
  ]);
  expect(byDay([])).toEqual([]);
});
