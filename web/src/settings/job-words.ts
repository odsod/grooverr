import { isFieldSet } from "@bufbuild/protobuf";

import { counted } from "@/components/counted";
import { type Job, Job_State, Job_Type, JobSchema } from "@/gen/api/grooverr/v1/job_pb";

const UNITS: [number, string][] = [
  [24 * 60 * 60, "d"],
  [60 * 60, "h"],
  [60, "min"],
  [1, "s"],
];

/** In its two largest units, such as `2 min 5 s`. All that is shorter than a second is `1 s`. */
export function durationText(milliseconds: number): string {
  let left = Math.max(1, Math.round(milliseconds / 1000));
  const parts: string[] = [];
  for (const [size, unit] of UNITS) {
    const count = Math.floor(left / size);
    left %= size;
    if (count > 0) parts.push(`${count} ${unit}`);
    else if (parts.length > 0) break;
  }
  return parts.slice(0, 2).join(" ");
}

/** What it does, or did. `site` is the name of the site that it is about. */
export function jobName({ state, type }: Job, site: string): string {
  const isRunning = state === Job_State.RUNNING;
  if (type === Job_Type.LIBRARY_SYNC_MEASUREMENT) return `${isRunning ? "Checking" : "Checked"} the sync of songs`;
  return `${isRunning ? "Reading" : "Read"} ${type === Job_Type.SONG_FOLDER_REFRESH ? "the library" : site}`;
}

/** How far it is, or what came of it. Why it failed is in its problems. */
export function resultText(job: Job): string {
  const { state, type, doneCount, totalCount, newSongCount, changedSongCount, deletedSongCount } = job;
  if (state === Job_State.FAILED) return "Failed";
  const isLibrary = type === Job_Type.SONG_FOLDER_REFRESH;
  const isSync = type === Job_Type.LIBRARY_SYNC_MEASUREMENT;
  if (state === Job_State.RUNNING && (isLibrary || isSync)) {
    if (isFieldSet(job, JobSchema.field.totalCount) && totalCount > 0)
      return `${doneCount.toLocaleString("en")} of ${counted(totalCount, "song")}`;
    return isSync ? "Looking for songs" : "Looking for changes";
  }
  if (isSync) return counted(doneCount, "song") + (state === Job_State.STOPPED ? ". Stopped before the end" : "");
  const songs = [
    newSongCount > 0 && `${counted(newSongCount, "song")} new`,
    changedSongCount > 0 && `${counted(changedSongCount, "song")} changed`,
    deletedSongCount > 0 && `${counted(deletedSongCount, "song")} gone`,
  ];
  const what = isLibrary ? songs.filter(Boolean).join(", ") || "Nothing new" : `${counted(doneCount, "list")} read`;
  return state === Job_State.STOPPED ? `${what}. The server stopped before the end` : what;
}
