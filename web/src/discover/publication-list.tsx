import { isFieldSet } from "@bufbuild/protobuf";
import { cn } from "cn";
import { ChevronRightIcon } from "lucide-react";
import type { ReactNode } from "react";

import { UNKNOWN } from "@/charts/format";
import { counted } from "@/components/counted";
import { LevelBars } from "@/components/level-bars";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { siteOf } from "@/discover/format";
import { GetButton } from "@/discover/get-button";
import { type Columns, columnsOf, entryIn, PopularityHeadings, PopularityOf } from "@/discover/popularity";
import { PublicationDetails } from "@/discover/publication-details";
import { Tags } from "@/discover/publication-facts";
import { SiteBadge } from "@/discover/site-badge";
import { useEventNames, usePublications, useSiteNames } from "@/discover/use-catalogue";
import type { Wanted } from "@/discover/use-downloads";
import { type Publication, PublicationSchema } from "@/gen/api/grooverr/v1/publication_pb";
import type { LevelRange } from "@/songs/levels";

/** What is open, and how to open or get something else. */
export type Opened = {
  pack: string | undefined;
  onPack: (pack: string | undefined) => void;
  song: string | undefined;
  onSong: (song: string | undefined) => void;
  onGet: (wanted: Wanted) => void;
};

export const ROW =
  "wheel relative flex min-h-14 items-center gap-3 border-b px-3 py-1.5 hover:bg-muted has-[>button[aria-current=true]]:bg-accent";
/** The whole row takes the press, but what is above it, such as "Get". */
export const OPEN =
  "min-w-0 cursor-pointer text-left outline-none after:absolute after:inset-0 after:rounded-[inherit] focus-visible:after:outline-2 focus-visible:after:outline-ring";

/** The columns beside the name. In a narrow list they are the second line. */
const SONGS = "@xl:w-20 @xl:shrink-0 @xl:text-right";
const LEVELS = "@xl:w-44 @xl:flex-none @xl:shrink-0";

type PublicationListProps = Opened & {
  /** Which packs, as the `filter` of ListPublications. */
  filter: string;
  orderBy?: string;
  /** The ranking whose numbers show. */
  ranking?: string | undefined;
  /** The levels that a person looks for. */
  levels?: LevelRange;
  /** Shows only so many, without a way to more. */
  only?: number;
  /** What it says if there is none. */
  empty: ReactNode;
};

/** Packs of all sites that open to their songs, as in the library. */
export function PublicationList({
  filter,
  orderBy,
  ranking,
  levels = {},
  only,
  empty,
  ...opened
}: PublicationListProps) {
  const list = usePublications(filter, orderBy);
  const shown = list.data?.pages.flatMap(({ results }) => results).slice(0, only) ?? [];
  const columns = columnsOf(shown.flatMap((each) => entryIn(ranking, each) ?? []));
  if (list.error) return <ErrorNotice error={list.error} />;
  if (!list.data) return <Waiting />;
  if (shown.length === 0) return <p className="border-b p-3 text-muted-foreground">{empty}</p>;
  return (
    // The room beside the open song decides what fits, and not the size of the window.
    <div className="@container">
      <div className="flex items-center gap-3 border-b px-3 py-1 text-xs text-muted-foreground">
        <span className="flex-1 tabular-nums">{counted(list.data.pages.at(-1)?.totalSize ?? 0, "pack")}</span>
        <span aria-hidden className="hidden gap-3 @xl:flex">
          <span className={SONGS}>Songs</span>
          <span className={LEVELS}>Levels</span>
          <PopularityHeadings {...columns} />
          {/* The place of Get. */}
          <span className="w-32 shrink-0" />
        </span>
      </div>
      <ul aria-label="Packs">
        {shown.map((publication) => (
          <PublicationRow
            key={publication.path}
            publication={publication}
            ranking={ranking}
            columns={columns}
            levels={levels}
            {...opened}
          />
        ))}
      </ul>
      {only === undefined && list.hasNextPage && (
        <ShowMore isBusy={list.isFetchingNextPage} onMore={() => void list.fetchNextPage()} />
      )}
    </div>
  );
}

type PublicationRowProps = Opened & {
  publication: Publication;
  ranking: string | undefined;
  columns: Columns;
  levels: LevelRange;
};

function PublicationRow({ publication, ranking, columns, levels, ...opened }: PublicationRowProps) {
  const siteName = useSiteNames();
  const eventName = useEventNames();
  const { path, displayName, releases, event, tags } = publication;
  const isOpen = path === opened.pack;
  const hasCount = isFieldSet(publication, PublicationSchema.field.songCount);
  return (
    <li>
      <div className={cn(ROW, isOpen && "bg-accent")}>
        <ChevronRightIcon className={cn("size-4 shrink-0 transition-transform", isOpen && "rotate-90")} />
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 @xl:flex-nowrap">
          <button
            type="button"
            aria-expanded={isOpen}
            onClick={() => opened.onPack(isOpen ? undefined : path)}
            className={cn(OPEN, "w-full @xl:w-auto @xl:flex-1")}
          >
            <span className="line-clamp-2 leading-tight font-medium wrap-anywhere @xl:line-clamp-1">{displayName}</span>
            <span className="mt-0.5 hidden items-center gap-1.5 overflow-hidden text-xs whitespace-nowrap text-muted-foreground @xl:flex">
              {[...new Set(releases.map(siteOf))].map((site) => (
                <SiteBadge key={site} name={siteName(site)} />
              ))}
              {event !== "" && <span className="truncate">{eventName(event)}</span>}
              <span className="flex shrink-0">
                <Tags tags={tags} />
              </span>
            </span>
          </button>
          <span className={cn("text-xs text-muted-foreground tabular-nums @xl:text-sm @xl:text-foreground", SONGS)}>
            {hasCount ? publication.songCount.toLocaleString("en") : UNKNOWN}
            <span className="@xl:sr-only"> {publication.songCount === 1 ? "song" : "songs"}</span>
          </span>
          <span className={cn("flex min-w-0 flex-1", LEVELS)}>
            <LevelBars levels={publication.levels} {...levels} />
          </span>
          <PopularityOf entry={entryIn(ranking, publication)} {...columns} />
        </div>
        <span className="relative">
          <GetButton publication={publication} onGet={opened.onGet} />
        </span>
      </div>
      {isOpen && <PublicationDetails publication={publication} opened={opened} />}
    </li>
  );
}

export function ShowMore({ isBusy, onMore }: { isBusy: boolean; onMore: () => void }) {
  return (
    <Button variant="ghost" className="w-full" disabled={isBusy} onClick={onMore}>
      Show more
    </Button>
  );
}

/** A part of a list that is not there yet. */
export function Waiting() {
  return <output aria-label="Loading" className="block h-28 animate-pulse border-b bg-muted" />;
}
