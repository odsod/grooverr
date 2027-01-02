import { expect, test } from "vitest";

import { readRule } from "@/courses/rule";

const NO_LEVEL = { minLevel: 0, maxLevel: 0 };

test.each([
  ["*", { minLevel: 7, maxLevel: 8 }, { parts: [], min: 7, max: 8 }],
  ["Pack One/*", { minLevel: 7, maxLevel: 7 }, { parts: ["from Pack One"], min: 7, max: 7 }],
  ["BEST3", NO_LEVEL, { parts: ["the most played by all players, number 3"] }],
  ["METER=8", NO_LEVEL, { parts: [], min: 8, max: 8 }],
  ["METER=8-9:BPMRANGE=120-140:DURATION=90-125", NO_LEVEL, { parts: ["120-140 BPM", "1:30 to 2:05"], min: 8, max: 9 }],
  ["GROUP=One\\: Two:SORT=FewestPlays,1", NO_LEVEL, { parts: ["from One: Two", "the least played by all players"] }],
  ["GENRE=Trance", NO_LEVEL, { parts: ["GENRE=Trance"] }],
])("reads %s", (rule, levels, expected) => {
  expect(readRule(rule, levels)).toEqual(expected);
});
