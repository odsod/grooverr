import { type Timestamp, timestampDate } from "@bufbuild/protobuf/wkt";

import type { Event } from "@/gen/api/grooverr/v1/event_pb";

/** The path of the site that a release or a ranking is on, such as `indexers/arrowcloud`. */
export function siteOf(path: string): string {
  return path.split("/").slice(0, 2).join("/");
}

/** The pack of a song, in the library or in the catalogue. Empty if there is no song. */
export function packOf(song: string): string {
  return siteOf(song);
}

export function sizeText(bytes: bigint): string {
  const megabytes = Number(bytes) / 1e6;
  if (megabytes < 1) return "less than 1 MB";
  return megabytes < 1000 ? `${Math.round(megabytes)} MB` : `${(megabytes / 1000).toFixed(1)} GB`;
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

/** What an event says below its name. */
export function eventAbout(event: Event): string {
  const { year, location, organizer } = event;
  return [eventDays(event) || year || "", location, organizer && `by ${organizer}`].filter(Boolean).join(" · ");
}

export function scoreText(score: number): string {
  return score.toLocaleString("en", { maximumFractionDigits: 2 });
}
