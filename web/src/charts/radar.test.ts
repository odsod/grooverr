import { create, type MessageInitShape } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { pointOf, radarOf } from "@/charts/radar";
import { type Chart_StatsSchema, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";

const radar = (stats?: MessageInitShape<typeof Chart_StatsSchema>) =>
  radarOf(create(ChartSchema, stats ? { stats } : {}));

const twist = (stats: MessageInitShape<typeof Chart_StatsSchema>) => radar(stats)?.[4];

const COUNTED = {
  stepCount: 1000,
  peakNotesPerSecond: 8,
  measureCount: 100,
  timedStreamMeasureCount: 40,
  holdCount: 100,
  rollCount: 25,
  jumpCount: 100,
  crossoverCount: 50,
  footswitchCount: 40,
  sideswitchCount: 1,
  jackCount: 14,
  bracketCount: 20,
};

test("each axis has its own formula and edge, in the order of the PRD", () => {
  const axes = radar(COUNTED)?.map(({ name, text, share }) => [name, text, share]);
  expect(axes).toEqual([
    ["Speed", "8.0/s", 0.5],
    ["Stream", "40%", 0.5],
    ["Holds", "13%", 0.5],
    ["Jumps", "10%", 0.5],
    ["Twist", "5%", 0.5],
    ["Tricks", "8%", 0.5],
  ]);
});

test("the counts behind a value leave out what is not there", () => {
  const counts = radar({ ...COUNTED, bracketCount: 0, crossoverCount: 0 })?.map((axis) => axis.counts);
  expect(counts).toEqual([
    "8.0 notes in one second",
    "40 measures of stream in 100 measures",
    "100 holds, 25 rolls in 1,000 steps",
    "100 jumps in 1,000 steps",
    "None in 1,000 steps",
    "40 footswitches, 1 sideswitch, 14 jacks in 1,000 steps",
  ]);
});

test("a value above the edge stays on the edge, and its text is the real one", () => {
  const axes = radar({ ...COUNTED, timedStreamMeasureCount: 100, peakNotesPerSecond: 20 });
  expect(axes?.slice(0, 2)).toMatchObject([
    { text: "20.0/s", share: 1 },
    { text: "100%", share: 1 },
  ]);
});

test("zero, a little and not known are three things", () => {
  const { crossoverCount: _, ...withoutFeet } = COUNTED;
  expect(twist({ ...COUNTED, crossoverCount: 0 })).toMatchObject({ text: "0%", share: 0 });
  expect(twist({ ...COUNTED, crossoverCount: 1 })).toMatchObject({ text: "<1%" });
  expect(twist(withoutFeet)).toMatchObject({ text: "not known", share: undefined });
});

test("a chart without counted steps has no radar", () => {
  expect(radar()).toBeUndefined();
  expect(radar({ stepCount: 0 })).toBeUndefined();
});

test("zero is on the inner ring, and half is halfway between it and the edge", () => {
  expect(pointOf(0, 0).y).toBeCloseTo(-10);
  expect(pointOf(0, 0.5).y).toBeCloseTo(-55);
  expect(pointOf(3, 1).y).toBeCloseTo(100);
  // The second axis is to the right of the first.
  expect(pointOf(1, 1).x).toBeCloseTo(86.6, 1);
  expect(pointOf(1, 1).y).toBeCloseTo(-50);
});
