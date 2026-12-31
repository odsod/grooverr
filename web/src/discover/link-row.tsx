import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { ExternalLinkIcon } from "lucide-react";

import { OPEN, ROW } from "@/components/row";
import { Button } from "@/components/ui/button";
import { eventAbout } from "@/discover/format";
import type { DiscoverSearch } from "@/discover/search";
import { resultsOf, useEvents } from "@/discover/use-catalogue";

type LinkRowProps = {
  name: string;
  about?: string | false;
  /** Which packs it leads to. Not set if there are none for sure. */
  search: DiscoverSearch | undefined;
  /** In a top list. */
  place?: number;
};

/** An event or a step artist. A press shows the packs. */
export function LinkRow({ name, about, search, place }: LinkRowProps) {
  return (
    <li className={cn(ROW, "min-h-11")}>
      {place !== undefined && (
        <span className="w-8 shrink-0 text-right text-muted-foreground tabular-nums">{place}</span>
      )}
      <div className="min-w-0 flex-1">
        {search ? (
          <Link
            to="/discover"
            search={{ show: "packs", ...search }}
            className={cn(OPEN, "block font-medium wrap-anywhere")}
          >
            {name}
          </Link>
        ) : (
          <span className="block font-medium wrap-anywhere">{name}</span>
        )}
        {about && <span className="block truncate text-xs text-muted-foreground">{about}</span>}
      </div>
    </li>
  );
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
