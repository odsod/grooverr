import { isFieldSet } from "@bufbuild/protobuf";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";

import { counted } from "@/components/counted";
import { OPEN } from "@/components/row";
import { eventDays, untilText } from "@/discover/format";
import { type Event, Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";

/** So many fit beside each other. */
export const CARDS = 4;

/** Events that are on, or come soon. A press shows the packs. */
export function EventCards({ events }: { events: Event[] }) {
  return (
    <div className="@container border-b">
      <ul aria-label="Active events" className="grid gap-2 p-2 @xl:grid-cols-2 @4xl:grid-cols-4">
        {events.map((event) => (
          <EventCard key={event.path} event={event} />
        ))}
      </ul>
    </div>
  );
}

function EventCard({ event }: { event: Event }) {
  const { path, displayName, state, year, startDate, location, publicationCount, publicationWeeklyPlayCount } = event;
  const isOn = state === Event_State.CURRENT;
  const when = isOn ? "On now" : state === Event_State.UPCOMING && startDate ? untilText(startDate) : String(year);
  const isPlayed = isFieldSet(event, EventSchema.field.publicationWeeklyPlayCount);
  return (
    <li className="relative grid content-start gap-1 rounded-md border bg-card px-3 py-2 text-card-foreground hover:bg-muted">
      <div className="flex items-start justify-between gap-2">
        <Link
          to="/discover"
          search={{ show: "packs", event: path }}
          className={cn(OPEN, "font-display text-lg leading-tight wrap-anywhere")}
        >
          {displayName}
        </Link>
        <span
          className={cn(
            "shrink-0 rounded-sm border border-primary px-1 text-xs",
            isOn ? "bg-primary text-primary-foreground" : "text-primary",
          )}
        >
          {when}
        </span>
      </div>
      <p className="truncate text-xs text-muted-foreground">
        {[eventDays(event), location].filter(Boolean).join(" · ")}
      </p>
      <p className="mt-auto tabular-nums">
        {publicationCount === 0 ? "No packs yet" : counted(publicationCount, "pack")}
        {isPlayed && ` · ${counted(publicationWeeklyPlayCount, "play")} this week`}
      </p>
    </li>
  );
}
