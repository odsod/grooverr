import { timestampDate } from "@bufbuild/protobuf/wkt";

import { type Indexer, Indexer_Provides, Indexer_State } from "@/gen/api/grooverr/v1/indexer_pb";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";

const PROVIDES: Record<Indexer_Provides, string> = {
  [Indexer_Provides.PROVIDES_UNSPECIFIED]: "",
  [Indexer_Provides.RELEASES]: "downloads",
  [Indexer_Provides.LEVELS]: "levels",
  [Indexer_Provides.PLAY_COUNTS]: "plays",
  [Indexer_Provides.CHARTS]: "the packs of a song",
  [Indexer_Provides.TAGS]: "tags",
  [Indexer_Provides.EVENTS]: "events",
  [Indexer_Provides.STEP_ARTISTS]: "step artists",
  [Indexer_Provides.PLAYERS]: "players",
};

/** Such as `downloads, levels and tags`. */
export function givesText({ provides }: Pick<Indexer, "provides">): string {
  // A newer server can have one that this page does not know.
  return new Intl.ListFormat("en-GB").format(provides.map((each) => PROVIDES[each]).filter(Boolean));
}

const DAY_MS = 24 * 60 * 60 * 1000;

function startOf(day: Date): number {
  return new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime();
}

/** `yesterday`, `today`, `tomorrow`, or a date such as `3 Jan 2027`. */
export function dayWord(date: Date, now = new Date()): string {
  // Rounded, because a day in spring has 23 hours.
  const days = Math.round((startOf(date) - startOf(now)) / DAY_MS);
  if (Math.abs(days) > 1) return date.toLocaleDateString("en-GB", { dateStyle: "medium" });
  return new Intl.RelativeTimeFormat("en-GB", { numeric: "auto" }).format(days, "day");
}

/** Such as `tomorrow at 14:10`. */
export function timeWord(date: Date, now = new Date()): string {
  return `${dayWord(date, now)} at ${date.toLocaleTimeString("en-GB", { timeStyle: "short" })}`;
}

/** The last call to the site failed, and `problems` says why. */
export function isInTrouble({ state }: Pick<Indexer, "state">): boolean {
  return state === Indexer_State.SUSPENDED || state === Indexer_State.FAILED;
}

/** Why a site gives nothing new, how old its list is, and when Grooverr asks it again. */
export function siteTrouble(site: Indexer, now = new Date()): string {
  const { displayName, problems, readTime, retryTime } = site;
  const [problem] = isInTrouble(site) ? problems : [];
  const why =
    problem === undefined
      ? `Grooverr gets nothing from ${displayName} now.`
      : problem.reason === Problem_Reason.INDEXER_BLOCKED
        ? `${displayName} blocks programs.`
        : `${displayName}: ${problem.message}`;
  return [
    why,
    readTime && `Its list is from ${dayWord(timestampDate(readTime), now)}.`,
    retryTime && timestampDate(retryTime) > now && `Grooverr asks again ${timeWord(timestampDate(retryTime), now)}.`,
  ]
    .filter(Boolean)
    .join(" ");
}
