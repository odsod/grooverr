import { describe, expect, test } from "vitest";

import { withoutRoom } from "@/components/table/fit";

const columns = [
  { id: "name", width: 10, stays: true },
  { id: "songs", width: 4, stays: false },
  { id: "levels", width: 8, stays: false },
  { id: "year", width: 2, stays: false },
];

describe("the columns without room", () => {
  test.each([
    [31, []],
    [28, ["year"]],
    [26, ["levels", "year"]],
    [10, ["songs", "levels", "year"]],
  ])("in %i rem, the last ones go first", (room, gone) => {
    expect(withoutRoom(columns, { room, actions: 2 })).toEqual(gone);
  });

  test("the one that sorts the list is the last to go", () => {
    expect(withoutRoom(columns, { room: 18, actions: 2, sortedBy: "year" })).toEqual(["songs", "levels"]);
  });
});
