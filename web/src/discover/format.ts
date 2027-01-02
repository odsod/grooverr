import { isFieldSet } from "@bufbuild/protobuf";
import { type Timestamp, timestampDate } from "@bufbuild/protobuf/wkt";

import { type Event, Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";

/** The path of the site that a release is on, such as `sites/arrowcloud`. */
export function siteOf(path: string): string {
  return path.split("/").slice(0, 2).join("/");
}

/** The pack of a song, in the library or in the catalogue. Empty if there is no song. */
export function packOf(song: string): string {
  return siteOf(song);
}

export function sizeText(bytes: bigint): string {
  const megabytes = Number(bytes) / 1e6;
  if (megabytes < 1) return "<1 MB";
  if (megabytes < 1000) return `${Math.round(megabytes)} MB`;
  const gigabytes = megabytes / 1000;
  return gigabytes < 1000 ? `${gigabytes.toFixed(1)} GB` : `${(gigabytes / 1000).toFixed(1)} TB`;
}

/** Such as `1 Mar 2026`. */
export function dayText(time: Timestamp): string {
  return timestampDate(time).toLocaleDateString("en-GB", { dateStyle: "medium" });
}

/** The days of an event, as far as they are known, such as `20 Mar – 20 Jun 2026`. Empty if none is. */
export function eventDays({ startDate, endDate }: Pick<Event, "startDate" | "endDate">): string {
  // A date without a time is one in UTC.
  const format = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeZone: "UTC" });
  if (startDate && endDate) return format.formatRange(new Date(startDate), new Date(endDate));
  if (startDate) return `from ${format.format(new Date(startDate))}`;
  return endDate ? `until ${format.format(new Date(endDate))}` : "";
}

const DAY_MS = 86_400_000;

/** How long until a day, such as `In 6 weeks`. */
export function untilText(date: string, now = new Date()): string {
  const days = Math.max(0, Math.ceil((new Date(date).getTime() - now.getTime()) / DAY_MS));
  const format = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  const text =
    days < 14
      ? format.format(days, "day")
      : days < 70
        ? format.format(Math.round(days / 7), "week")
        : format.format(Math.round(days / 30.4), "month");
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const byStart = (a: Event, b: Event) => (a.startDate || "9").localeCompare(b.startDate || "9");
const byPlays = (a: Event, b: Event) => b.arrowcloudWeeklyPlayCount - a.arrowcloudWeeklyPlayCount;

/** Those to show first: what is on now, then what people play although nobody knows its dates, then what comes, the next one first. */
export function activeEvents(events: Event[]): Event[] {
  const { year } = EventSchema.field;
  // An event of a year that is over has the state `PAST`.
  const isPlayed = (event: Event) =>
    event.state === Event_State.STATE_UNSPECIFIED && isFieldSet(event, year) && event.arrowcloudWeeklyPlayCount > 0;
  return [
    ...events.filter(({ state }) => state === Event_State.CURRENT).toSorted(byPlays),
    ...events.filter(isPlayed).toSorted(byPlays),
    ...events.filter(({ state }) => state === Event_State.UPCOMING).toSorted(byStart),
  ];
}

/** What an event says below its name. */
export function eventAbout(event: Event): string {
  const { year, location, organizer } = event;
  return [eventDays(event) || year || "", location, organizer && `by ${organizer}`].filter(Boolean).join(" · ");
}

export function scoreText(score: number): string {
  return score.toLocaleString("en", { maximumFractionDigits: 2 });
}
