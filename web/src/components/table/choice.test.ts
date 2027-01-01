import { expect, test } from "vitest";

import { NO_CHOICE, orderOf, readChoice, withOrder, withShown } from "@/components/table/choice";

const DEFAULTS = ["songs", "levels", "plays", "year"];

test("a moved column stays where it was put, also if our order changes", () => {
  const choice = withOrder(DEFAULTS, NO_CHOICE, ["year", "songs", "levels", "plays"]);
  expect(orderOf(DEFAULTS, choice)).toEqual(["year", "songs", "levels", "plays"]);
  expect(orderOf(["plays", "levels", "songs", "year"], choice)).toEqual(["year", "songs", "levels", "plays"]);
});

test("a new column comes behind the one that it is behind at first, and one that is gone goes", () => {
  const choice = { shown: {}, order: ["year", "gone", "songs", "levels", "plays"] };
  expect(orderOf(["added", "songs", "genre", "levels", "plays", "year"], choice)).toEqual([
    "added",
    "year",
    "songs",
    "genre",
    "levels",
    "plays",
  ]);
});

test("a place without all columns moves only its own", () => {
  const choice = withOrder(DEFAULTS, NO_CHOICE, ["year", "levels", "songs"]);
  expect(choice.order).toEqual(["year", "levels", "plays", "songs"]);
});

test("only what is not as at first is kept", () => {
  const moved = withOrder(DEFAULTS, NO_CHOICE, ["levels", "songs", "plays", "year"]);
  expect(withOrder(DEFAULTS, moved, DEFAULTS)).toEqual(NO_CHOICE);
  const hidden = withShown(NO_CHOICE, "year", false, true);
  expect(hidden.shown).toEqual({ year: false });
  expect(withShown(hidden, "year", true, true)).toEqual(NO_CHOICE);
});

test.each([null, "{}", "null", "7", '{"shown":null,"order":"songs"}', '{"shown":{"year":"no"},"order":[7]}'])(
  "%s in the browser is no choice",
  (saved) => {
    expect(readChoice(saved)).toEqual(NO_CHOICE);
  },
);
