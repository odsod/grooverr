import { expect, test } from "vitest";

import { eventDays, packOf, siteOf, sizeText } from "@/discover/format";

test("an event says the days that are known, and guesses none", () => {
  expect(eventDays({ startDate: "2026-03-20", endDate: "2026-06-20" })).toBe("20 Mar\u2009–\u200920 Jun 2026");
  expect(eventDays({ startDate: "2026-03-20", endDate: "" })).toBe("from 20 Mar 2026");
  expect(eventDays({ startDate: "", endDate: "2026-06-20" })).toBe("until 20 Jun 2026");
  expect(eventDays({ startDate: "", endDate: "" })).toBe("");
});

test("a size is short", () => {
  expect(sizeText(400_000n)).toBe("less than 1 MB");
  expect(sizeText(45_000_000n)).toBe("45 MB");
  expect(sizeText(1_250_000_000n)).toBe("1.3 GB");
});

test("a path says its site or its pack", () => {
  expect(siteOf("indexers/a/rankings/b/entries/c")).toBe("indexers/a");
  expect(packOf("packs/a/songs/b")).toBe("packs/a");
  expect(packOf("")).toBe("");
});
