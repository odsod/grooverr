import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { activeEvents, eventDays, packOf, siteOf, sizeText, untilText } from "@/discover/format";
import { Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";

test("an event says the days that are known, and guesses none", () => {
  expect(eventDays({ startDate: "2026-03-20", endDate: "2026-06-20" })).toBe("20 Mar\u2009–\u200920 Jun 2026");
  expect(eventDays({ startDate: "2026-03-20", endDate: "" })).toBe("from 20 Mar 2026");
  expect(eventDays({ startDate: "", endDate: "2026-06-20" })).toBe("until 20 Jun 2026");
  expect(eventDays({ startDate: "", endDate: "" })).toBe("");
});

test("the time until an event is in the unit that fits", () => {
  const now = new Date("2026-12-31T10:00:00Z");
  expect(untilText("2026-12-31", now)).toBe("Today");
  expect(untilText("2027-01-01", now)).toBe("Tomorrow");
  expect(untilText("2027-02-11", now)).toBe("In 6 weeks");
  expect(untilText("2027-06-30", now)).toBe("In 6 months");
});

const event = (displayName: string, facts: object) => create(EventSchema, { displayName, ...facts });

test("active is what is on, what people play although it has no dates, and what comes, in this order", () => {
  const events = [
    event("Later", { state: Event_State.UPCOMING, startDate: "2027-05-01" }),
    event("Sooner", { state: Event_State.UPCOMING, startDate: "2027-02-01" }),
    event("Over", { state: Event_State.PAST, year: 2025, arrowcloudWeeklyPlayCount: 900 }),
    event("Played", { year: 2026, arrowcloudWeeklyPlayCount: 40 }),
    event("Not played", { year: 2026, arrowcloudWeeklyPlayCount: 0 }),
    event("No year", { arrowcloudWeeklyPlayCount: 5 }),
    event("On", { state: Event_State.CURRENT, year: 2026 }),
  ];
  expect(activeEvents(events).map(({ displayName }) => displayName)).toEqual(["On", "Played", "Sooner", "Later"]);
});

test("a size is short", () => {
  expect(sizeText(400_000n)).toBe("<1 MB");
  expect(sizeText(45_000_000n)).toBe("45 MB");
  expect(sizeText(1_250_000_000n)).toBe("1.3 GB");
  expect(sizeText(2_711_700_000_000n)).toBe("2.7 TB");
});

test("a path says its site or its pack", () => {
  expect(siteOf("sites/a/releases/b")).toBe("sites/a");
  expect(packOf("packs/a/songs/b")).toBe("packs/a");
  expect(packOf("")).toBe("");
});
