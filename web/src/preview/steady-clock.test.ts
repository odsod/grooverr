import { expect, test } from "vitest";

import { SteadyClock } from "@/preview/steady-clock";

/** A clock of sound that goes on in blocks of 10 ms, and is 5 s behind the computer. */
const inBlocks = (computer: number) => Math.floor((computer - 5) / 0.01) * 0.01;

test("steps of the sound do not show", () => {
  const clock = new SteadyClock();
  const errors = Array.from({ length: 600 }, (_, picture) => {
    const computer = 100 + picture / 60;
    clock.measure(inBlocks(computer), computer);
    // The mean is half a block behind.
    return Math.abs(clock.at(computer) - (computer - 5.005));
  });
  expect(Math.max(...errors.slice(30))).toBeLessThan(0.002);
});

test("a small drift is followed, and a jump is taken at once", () => {
  const clock = new SteadyClock();
  for (let computer = 0; computer < 60; computer += 1 / 60) clock.measure(computer * 1.0001, computer);
  expect(clock.at(60)).toBeCloseTo(60.006, 3);
  clock.measure(58, 60);
  expect(clock.at(60)).toBe(58);
});
