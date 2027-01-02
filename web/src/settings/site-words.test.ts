import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { expect, test } from "vitest";

import { Problem_Reason, ProblemSchema } from "@/gen/api/grooverr/v1/problem_pb";
import { Site_Provides, Site_State, SiteSchema } from "@/gen/api/grooverr/v1/site_pb";
import { dayWord, givesText, isInTrouble, siteTrouble } from "@/settings/site-words";

const now = new Date(2026, 11, 30, 18, 0);
const siteWith = (reason: Problem_Reason, message: string) =>
  create(SiteSchema, {
    displayName: "Step Harbor",
    state: Site_State.SUSPENDED,
    problems: [create(ProblemSchema, { reason, message })],
    readTime: timestampFromDate(new Date(2026, 11, 29, 23, 59)),
    retryTime: timestampFromDate(new Date(2026, 11, 31, 14, 10)),
  });

test("a day near now has a word, and others have a date", () => {
  expect(dayWord(new Date(2026, 11, 30, 0, 1), now)).toBe("today");
  expect(dayWord(new Date(2027, 0, 3), now)).toBe("3 Jan 2027");
});

test("a site in trouble says why, how old its list is, and when it is asked again", () => {
  expect(siteTrouble(siteWith(Problem_Reason.SITE_BLOCKED, "Refused."), now)).toBe(
    "Step Harbor blocks programs. Its list is from yesterday. Grooverr asks again tomorrow at 14:10.",
  );
  expect(siteTrouble(siteWith(Problem_Reason.SITE_DOWN, "The site did not answer."), now)).toMatch(
    /^Step Harbor: The site did not answer. Its list/,
  );
  expect(siteTrouble(create(SiteSchema, { displayName: "Step Harbor", state: Site_State.ACTIVE }), now)).toBe(
    "Grooverr gets nothing from Step Harbor now.",
  );
});

test("a site that is read for the first time is not in trouble", () => {
  expect(isInTrouble({ state: Site_State.INITIALIZING })).toBe(false);
  expect(isInTrouble({ state: Site_State.FAILED })).toBe(true);
});

test("what a site gives is a sentence", () => {
  const { RELEASES, LEVELS, TAGS } = Site_Provides;
  expect(givesText({ provides: [RELEASES, LEVELS, TAGS] })).toBe("downloads, levels and tags");
});
