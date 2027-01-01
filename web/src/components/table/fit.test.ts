import { expect, test } from "vitest";

import { fit } from "@/components/table/fit";

const columns = [
  { id: "name", width: 10, stays: true },
  { id: "songs", width: 4, stays: false },
  { id: "levels", width: 8, stays: false },
  { id: "year", width: 2, stays: false },
];

test.each([
  [31, []],
  [28, ["year"]],
  [26, ["levels", "year"]],
])("in %i rem, the last columns go first", (room, withoutRoom) => {
  expect(fit(columns, { room, actions: 2 })).toEqual({ isNarrow: false, withoutRoom });
});

test("the one that sorts the list is the last to go", () => {
  expect(fit(columns, { room: 21, actions: 2, sortedBy: "year" }).withoutRoom).toEqual(["songs", "levels"]);
});

test("a phone is narrow, also if no other column is wanted", () => {
  expect(fit(columns, { room: 18, actions: 2 })).toEqual({
    isNarrow: true,
    withoutRoom: ["songs", "levels", "year"],
  });
  expect(fit(columns.slice(0, 1), { room: 18, actions: 2 })).toEqual({ isNarrow: true, withoutRoom: [] });
});
