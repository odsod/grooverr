import { isFieldSet } from "@bufbuild/protobuf";
import { ExternalLinkIcon } from "lucide-react";

import { counted } from "@/components/counted";
import { ListSection } from "@/components/list-section";
import { Button } from "@/components/ui/button";
import { eventAbout, eventDays } from "@/discover/format";
import { COLUMNS, Headings, LinkRow, PackNumbers } from "@/discover/link-row";
import { resultsOf, useEvents } from "@/discover/use-catalogue";
import { type Event, Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";

const WHEN = "hidden w-44 shrink-0 truncate @3xl:block";
const PLACE = "hidden w-32 shrink-0 truncate @5xl:block";
const ORGANIZER = "hidden w-36 shrink-0 truncate @6xl:block";

type EventListProps = {
  events: Event[];
  /** With a heading for what is on now, what comes, and each year. Only in the order of time. */
  hasParts: boolean;
};

export function EventList({ events, hasParts }: EventListProps) {
  return (
    <div className="@container">
      <Headings name="Event">
        <span className={WHEN}>When</span>
        <span className={PLACE}>Place</span>
        <span className={ORGANIZER}>Organizer</span>
        <span className={COLUMNS.number}>Packs</span>
        <span className={COLUMNS.number}>In library</span>
        <span className={COLUMNS.plays}>Plays this week</span>
      </Headings>
      {hasParts ? (
        // The server has them in this order.
        [...Map.groupBy(events, partOf)].map(([part, own]) => (
          <ListSection key={part} name={part} note={String(own.length)}>
            {own.map(eventRow)}
          </ListSection>
        ))
      ) : (
        <ul aria-label="Events">{events.map(eventRow)}</ul>
      )}
    </div>
  );
}

function eventRow(event: Event) {
  const { path, displayName, location, organizer, year, publicationCount, publicationWeeklyPlayCount } = event;
  const when = eventDays(event) || (year === 0 ? "" : String(year));
  const plays = publicationWeeklyPlayCount > 0 && counted(publicationWeeklyPlayCount, "play");
  return (
    <LinkRow
      key={path}
      name={displayName}
      search={{ event: path }}
      narrow={[when, counted(publicationCount, "pack"), plays].filter(Boolean).join(" · ")}
    >
      <span className={WHEN}>{when}</span>
      <span className={PLACE}>{location}</span>
      <span className={ORGANIZER}>{organizer}</span>
      <PackNumbers of={event} hasPlays={isFieldSet(event, EventSchema.field.publicationWeeklyPlayCount)} />
    </LinkRow>
  );
}

function partOf(event: Event): string {
  if (event.state === Event_State.CURRENT) return "On now";
  if (event.state === Event_State.UPCOMING) return "To come";
  return isFieldSet(event, EventSchema.field.year) ? String(event.year) : "Year not known";
}

/** The dates, the place and the page of the event whose packs show. */
export function OpenedEvent({ path }: { path: string }) {
  const event = resultsOf(useEvents().data).find((each) => each.path === path);
  if (!event) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-4">
      <p className="text-muted-foreground">{eventAbout(event)}</p>
      {event.pageUrl !== "" && (
        <Button asChild variant="ghost" className="h-8 px-2">
          <a href={event.pageUrl} target="_blank" rel="noreferrer">
            <ExternalLinkIcon />
            Page
          </a>
        </Button>
      )}
    </div>
  );
}
