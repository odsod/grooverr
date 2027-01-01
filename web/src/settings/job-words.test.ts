import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { Job_State as State, Job_Type as Type, JobSchema } from "@/gen/api/grooverr/v1/job_pb";

import { durationText, resultText } from "./job-words";

const SECOND = 1000;
const HOUR = 3600 * SECOND;

test("a time is in its two largest units", () => {
  expect(durationText(20)).toBe("1 s");
  expect(durationText(125 * SECOND)).toBe("2 min 5 s");
  expect(durationText(HOUR + 5 * SECOND)).toBe("1 h");
  expect(durationText(50 * HOUR)).toBe("2 d 2 h");
});

const library = { type: Type.LIBRARY_REFRESH };
const site = { type: Type.INDEXER_REFRESH };

test.each([
  ["Looking for changes", { ...library, state: State.RUNNING }],
  ["Looking for changes", { ...library, state: State.RUNNING, totalCount: 0 }],
  ["1,200 of 5,000 songs", { ...library, state: State.RUNNING, doneCount: 1200, totalCount: 5000 }],
  ["3 lists read", { ...site, state: State.RUNNING, doneCount: 3 }],
  ["1 song new, 2 songs gone", { ...library, state: State.SUCCEEDED, newSongCount: 1, deletedSongCount: 2 }],
  ["Nothing new", { ...library, state: State.SUCCEEDED, newSongCount: 0 }],
  ["1 list read. The server stopped before the end", { ...site, state: State.STOPPED, doneCount: 1 }],
  ["Failed", { ...site, state: State.FAILED, doneCount: 1 }],
])("%s", (text, job) => {
  expect(resultText(create(JobSchema, job))).toBe(text);
});
