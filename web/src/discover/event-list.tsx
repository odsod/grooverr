import { isFieldSet } from "@bufbuild/protobuf";
import { createColumnHelper } from "@tanstack/react-table";
import { ExternalLinkIcon } from "lucide-react";

import { counted } from "@/components/counted";
import { TableSection } from "@/components/list-section";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { Button } from "@/components/ui/button";
import { eventAbout, eventDays } from "@/discover/format";
import { packCounts } from "@/discover/pack-counts";
import { resultsOf, useEvents } from "@/discover/use-catalogue";
import { type Event, Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";

const helper = createColumnHelper<Features, Event>();

const whenOf = (event: Event) => eventDays(event) || (event.year === 0 ? "" : String(event.year));
const playsOf = (event: Event) =>
  isFieldSet(event, EventSchema.field.arrowcloudWeeklyPlayCount) ? event.arrowcloudWeeklyPlayCount : undefined;
const cut = ({ getValue }: { getValue: () => string }) => <span className="block truncate">{getValue()}</span>;

const COLUMNS = helper.columns([
  helper.accessor("displayName", {
    id: "display_name",
    header: "Event",
    enableHiding: false,
    meta: { width: 12, isName: true },
  }),
  helper.accessor(whenOf, { id: "year", header: "When", meta: { width: 11, words: whenOf }, cell: cut }),
  helper.accessor("location", {
    id: "location",
    header: "Place",
    meta: { width: 8, words: ({ location }) => location },
    cell: cut,
  }),
  helper.accessor("organizer", {
    id: "organizer",
    header: "Organizer",
    meta: { width: 9, words: ({ organizer }) => organizer },
    cell: cut,
  }),
  ...packCounts((event: Event) => event),
  helper.accessor((event) => playsOf(event)?.toLocaleString("en") ?? "", {
    id: "arrowcloud_weekly_play_count",
    header: "Plays this week",
    meta: {
      width: 7,
      align: "right",
      words: (event) => {
        const plays = playsOf(event);
        return plays ? counted(plays, "play") : "";
      },
    },
  }),
]);

type EventListProps = {
  events: Event[];
  /** With a heading for what is on now, what comes, and each year. Only in the order of time. */
  hasParts: boolean;
  /** The IDs of the columns whose site is off. */
  missing: string[];
  /** The `order_by` of the list. */
  orderBy: string | undefined;
};

export function EventList({ events, hasParts, missing, orderBy }: EventListProps) {
  const { table, layout, menu, measure } = useColumns({
    kind: "events",
    columns: COLUMNS,
    missing,
    rows: events,
    getRowId: ({ path }) => path,
    actions: 0,
    orderBy,
  });
  const showEvent = ({ path }: Event) => (
    <TableRow key={path} row={table.getRow(path)} layout={layout} link={{ event: path }} />
  );
  return (
    <Table ref={measure} aria-label="Events">
      <TableHeading table={table} layout={layout} menu={menu} />
      {hasParts ? (
        // The server has them in this order.
        [...Map.groupBy(events, partOf)].map(([part, own]) => (
          <TableSection key={part} name={part} note={String(own.length)}>
            {own.map(showEvent)}
          </TableSection>
        ))
      ) : (
        <tbody className="block">{events.map(showEvent)}</tbody>
      )}
    </Table>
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
