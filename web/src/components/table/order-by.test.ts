import { expect, test } from "vitest";

import { toOrderBy, toSorting } from "@/components/table/order-by";

test("an order of the API is the sorting of a table, and back", () => {
  const sorting = [
    { id: "stats.movement_rating", desc: true },
    { id: "display_name", desc: false },
  ];
  expect(toSorting("-stats.movement_rating, display_name")).toEqual(sorting);
  expect(toOrderBy(sorting)).toBe("-stats.movement_rating,display_name");
  expect(toSorting(undefined)).toEqual([]);
});
