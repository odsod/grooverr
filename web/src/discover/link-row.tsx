import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import type { ReactNode } from "react";

import { OPEN, ROW } from "@/components/row";
import type { DiscoverSearch } from "@/discover/search";
import type { Event } from "@/gen/api/grooverr/v1/event_pb";
import type { StepArtist } from "@/gen/api/grooverr/v1/step_artist_pb";

/** The columns that events and step artists share. A narrow row has the most important of them below the name. */
export const COLUMNS = {
  number: "hidden w-16 shrink-0 text-right tabular-nums @3xl:block",
  plays: "hidden w-32 shrink-0 text-right tabular-nums @3xl:block",
};
const PLACE = "w-8 shrink-0 text-right text-muted-foreground tabular-nums";

type HeadingsProps = { name: string; hasPlaces?: boolean; children: ReactNode };

/** The names of the columns. The list around it is a `@container`. */
export function Headings({ name, hasPlaces = false, children }: HeadingsProps) {
  return (
    <div aria-hidden className="hidden h-7 items-center gap-3 border-b px-3 text-xs text-muted-foreground @3xl:flex">
      {hasPlaces && <span className={PLACE}>Place</span>}
      <span className="flex-1">{name}</span>
      {children}
    </div>
  );
}

type LinkRowProps = {
  name: string;
  /** Other names of it. */
  about?: string | false;
  /** Which packs it leads to. */
  search: DiscoverSearch;
  /** In a top list. */
  place?: number | undefined;
  /** What a narrow row says in the place of the columns. */
  narrow: string;
  /** The columns. */
  children: ReactNode;
};

/** An event or a step artist. A press shows the packs. */
export function LinkRow({ name, about, search, place, narrow, children }: LinkRowProps) {
  return (
    <li className={cn(ROW, "min-h-11")}>
      {place !== undefined && <span className={PLACE}>{place}</span>}
      <div className="min-w-0 flex-1">
        <Link
          to="/discover"
          search={{ show: "packs", ...search }}
          className={cn(OPEN, "block font-medium wrap-anywhere")}
        >
          {name}
        </Link>
        {about && <span className="block truncate text-xs text-muted-foreground">{about}</span>}
        <span className="block truncate text-xs text-muted-foreground tabular-nums @3xl:hidden">{narrow}</span>
      </div>
      {children}
    </li>
  );
}

type PackNumbersProps = {
  of: Event | StepArtist;
  /** A site has counted the plays of one of the packs. */
  hasPlays: boolean;
};

/** The numbers of the packs of an event or a step artist. */
export function PackNumbers({ of, hasPlays }: PackNumbersProps) {
  return (
    <>
      <span className={COLUMNS.number}>{of.publicationCount.toLocaleString("en")}</span>
      <span className={COLUMNS.number}>{of.libraryPublicationCount.toLocaleString("en")}</span>
      <span className={COLUMNS.plays}>{hasPlays && of.publicationWeeklyPlayCount.toLocaleString("en")}</span>
    </>
  );
}
