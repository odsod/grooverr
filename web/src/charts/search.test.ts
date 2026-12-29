import { expect, test } from "vitest";

import { chartFilter, readChartSearch } from "@/charts/search";

test("a search without words or levels finds all charts for one pad", () => {
  expect(chartFilter({})).toBe('steps_type == "DANCE_SINGLE"');
});

test("both levels must fit the same steps", () => {
  expect(chartFilter({ min: 7, max: 9 })).toBe(
    'steps_type == "DANCE_SINGLE" && steps.exists(s, s.level >= 7 && s.level <= 9)',
  );
});

test("a text cannot leave its quotes", () => {
  expect(chartFilter({ q: 'a") || path != ("\\' })).toBe(
    'steps_type == "DANCE_SINGLE" && search("a\\") || path != (\\"\\\\")',
  );
});

test("an address with nonsense is an address without it", () => {
  expect(readChartSearch({ q: "", min: "x", max: -1, chart: 7 })).toEqual({});
  expect(readChartSearch({ q: 303, min: 0, max: 12 })).toEqual({ q: "303", min: 0, max: 12 });
});
