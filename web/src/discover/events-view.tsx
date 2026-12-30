import { isFieldSet } from "@bufbuild/protobuf";
import { Link } from "@tanstack/react-router";
import { ExternalLinkIcon } from "lucide-react";

import { quote } from "@/api/filter";
import { ListSection } from "@/components/list-section";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { eventDays } from "@/discover/format";
import { OPEN, type Opened, PublicationList, ROW } from "@/discover/publication-list";
import { useEvents } from "@/discover/use-catalogue";
import { type Event, Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";

/** What is on now, then what comes, then the others by year. */
export function EventsView() {
  const { data, error } = useEvents();
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  if (data.results.length === 0)
    return <Notice title="No events">Grooverr has not read the list of events yet, or could not.</Notice>;
  return (
    <ListBox>
      {/* The server has them in this order. */}
      {[...Map.groupBy(data.results, partOf)].map(([part, events]) => (
        <ListSection key={part} name={part} note={String(events.length)}>
          {events.map((event) => (
            <li key={event.path} className={ROW}>
              <Link to="/discover" search={{ view: "events", event: event.path }} className={`${OPEN} flex-1`}>
                <span className="block truncate font-medium">{event.displayName}</span>
                <span className="block truncate text-xs text-muted-foreground">{aboutEvent(event)}</span>
              </Link>
            </li>
          ))}
        </ListSection>
      ))}
    </ListBox>
  );
}

function partOf(event: Event): string {
  if (event.state === Event_State.CURRENT) return "On now";
  if (event.state === Event_State.UPCOMING) return "To come";
  return isFieldSet(event, EventSchema.field.year) ? String(event.year) : "Year not known";
}

function aboutEvent(event: Event): string {
  const { location, organizer } = event;
  return [eventDays(event), location, organizer && `by ${organizer}`].filter(Boolean).join(" · ");
}

type EventPacksProps = Opened & { path: string };

/** The packs of one event, also those that the library has. */
export function EventPacks({ path, ...opened }: EventPacksProps) {
  const { data } = useEvents();
  const event = data?.results.find((each) => each.path === path);
  if (data && !event) return <Notice title="No such event">Its name can have changed. Look for it in the list.</Notice>;
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-4">
        <h2 className="font-display text-xl">{event?.displayName}</h2>
        <p className="text-muted-foreground">
          {event && [partOf(event), aboutEvent(event)].filter(Boolean).join(" · ")}
        </p>
        {event && event.pageUrl !== "" && (
          <Button asChild variant="ghost">
            <a href={event.pageUrl} target="_blank" rel="noreferrer">
              <ExternalLinkIcon />
              Page
            </a>
          </Button>
        )}
      </div>
      <ListBox key={path}>
        <PublicationList
          filter={`event == ${quote(path)}`}
          orderBy="display_name"
          empty="No site has a pack of this event yet."
          {...opened}
        />
      </ListBox>
    </>
  );
}
