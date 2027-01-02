import type { Timestamp } from "@bufbuild/protobuf/wkt";
import { Link } from "@tanstack/react-router";
import { createColumnHelper, type Row } from "@tanstack/react-table";
import { cn } from "cn";
import { Fragment, type ReactNode, useEffect, useRef } from "react";

import { counted } from "@/components/counted";
import { LevelBars, levelsText } from "@/components/level-bars";
import { added } from "@/components/table/added";
import type { Features } from "@/components/table/features";
import { playCount } from "@/components/table/play-count";
import { TableRow } from "@/components/table/table";
import { type TableLayout, useColumns } from "@/components/table/use-columns";
import { WeeklyLine } from "@/components/weekly-line";
import { sizeText } from "@/discover/format";
import type { DiscoverSearch } from "@/discover/search";
import type { LevelCount } from "@/gen/api/grooverr/v1/level_count_pb";
import type { LevelRange } from "@/songs/levels";

/** The numbers of sites that a list can show, with the names of their fields. */
const NUMBERS = {
  plays: {
    id: "arrowcloud_weekly_play_count",
    heading: "Plays this week",
    text: (value: number) => `${counted(value, "play")} this week`,
  },
  players: {
    id: "arrowcloud_weekly_player_count",
    heading: "Players this week",
    text: (value: number) => `${counted(value, "player")} this week`,
  },
  popularity: {
    id: "arrowcloud_popularity",
    heading: "Popularity",
    text: (value: number) => `popularity ${rounded(value)}`,
  },
  etternaPlays: {
    id: "etterna_online_play_count",
    heading: "Plays on Etterna",
    text: (value: number) => `${counted(value, "play")} on Etterna`,
  },
};
type PackNumber = keyof typeof NUMBERS;
/** With the number of each week, oldest first, if the site has it. */
type PackNumbers = Partial<Record<PackNumber, { value: number; byWeek?: number[] }>>;

type StepArtistName = { path: string; name: string };

/** What a row says about a pack. What nobody knows is not set or empty, and its place stays empty. */
export type PackFacts = {
  name: string;
  event?: { path: string; name: string; isOn: boolean } | undefined;
  tags: string[];
  stepArtists: StepArtistName[];
  songCount?: number | undefined;
  /** The library lacks some of its songs. */
  isIncomplete: boolean;
  /** How many songs it has as published, if the library lacks some. */
  publishedSongCount?: number | undefined;
  levels: LevelCount[];
  numbers: PackNumbers;
  year?: number | undefined;
  /** Only of a pack of the library. */
  playCount?: number;
  /** Only of a pack of the library: when it came. */
  createTime?: Timestamp | undefined;
  /** In Library how much space its files take, and in Discover the size of its download. */
  sizeBytes?: bigint | undefined;
};

/** One pack in a list. */
export type PackLine = {
  path: string;
  facts: PackFacts;
  /** The address of its picture, or empty if it has none. Not set in a list without pictures. */
  picture?: string;
  /** The levels that a person looks for. */
  levels?: LevelRange;
};

const helper = createColumnHelper<Features, PackLine>();

const NAME = helper.accessor(({ facts }) => facts.name, {
  id: "display_name",
  header: "Pack",
  enableHiding: false,
  meta: { width: 14, isName: true, below: ({ facts }) => <PackMarks facts={facts} /> },
});

/** Only in Library, because no site gives one. */
const PICTURE_COLUMN = helper.accessor(({ picture }) => picture ?? "", {
  id: "banner_url",
  header: "",
  enableHiding: false,
  enableSorting: false,
  meta: { width: 5.75 },
  cell: ({ row }) => <Picture url={row.original.picture ?? ""} name={row.original.facts.name} />,
});

const SONGS = helper.accessor(({ facts }) => songsText(facts), {
  id: "song_count",
  header: "Songs",
  meta: { width: 5, align: "right", words: ({ facts }) => songsText(facts, true) },
});

const LEVELS = helper.accessor(({ facts }) => levelsText(facts.levels), {
  id: "levels",
  header: "Levels",
  enableSorting: false,
  meta: { width: 10, words: ({ facts }) => levelsText(facts.levels) },
  cell: ({ row }) => <LevelBars levels={row.original.facts.levels} {...row.original.levels} />,
});

const SIZE = helper.accessor(({ facts }) => sizeOf(facts), {
  id: "size_bytes",
  header: "Size",
  meta: {
    width: 4.5,
    align: "right",
    title: "Of its download, or of all its files if it is in the library",
    words: ({ facts }) => sizeOf(facts),
  },
});

const YEAR = helper.accessor(({ facts }) => String(facts.year ?? ""), {
  id: "publish_time",
  header: "Year",
  // It is that of the sites, or else of the pack, and no list has this order.
  enableSorting: false,
  meta: { width: 2.5, align: "right", words: ({ facts }) => String(facts.year ?? "") },
});

/** The numbers that show at first. The others are there for who wants them. */
const USUAL: PackNumber[] = ["plays", "players"];

const numberColumn = (number: PackNumber) => {
  const { id, heading, text } = NUMBERS[number];
  const textOf = ({ facts }: PackLine) => {
    const found = facts.numbers[number];
    return found ? text(found.value) : "";
  };
  return helper.accessor(textOf, {
    id,
    header: heading,
    enableSorting: false,
    meta: { width: 7, words: textOf, ...(!USUAL.includes(number) && { isExtra: true }) },
    cell: ({ row }) => <NumberOfSite number={number} of={row.original.facts.numbers} />,
  });
};

const COLUMNS = helper.columns([
  PICTURE_COLUMN,
  NAME,
  SONGS,
  LEVELS,
  playCount(({ facts }: PackLine) => facts.playCount),
  numberColumn("plays"),
  numberColumn("players"),
  YEAR,
  SIZE,
  numberColumn("popularity"),
  numberColumn("etternaPlays"),
  added(({ facts }: PackLine) => facts.createTime),
]);

type PackTableOptions = {
  lines: PackLine[];
  /** The IDs of the columns that this place does not have. */
  missing: string[];
  /** The `order_by` of the list. */
  orderBy?: string | undefined;
  /** Not set if the headings do not sort. */
  onOrderBy?: ((orderBy: string) => void) | undefined;
};

/** The table of packs, the same in Library and in all of Discover. */
export function usePackTable({ lines, missing, orderBy, onOrderBy }: PackTableOptions) {
  return useColumns({
    kind: "packs",
    columns: COLUMNS,
    missing,
    rows: lines,
    getRowId: ({ path }) => path,
    actions: 8,
    orderBy,
    onOrderBy,
  });
}

type PackRowProps = {
  row: Row<Features, PackLine>;
  layout: TableLayout;
  isOpen: boolean;
  onToggle: () => void;
  /** What a person can do with it. */
  action: ReactNode;
  /** What shows below it when it is open. */
  children: ReactNode;
};

/** A pack, the same in Library and in all of Discover. */
export function PackRow({ row, layout, isOpen, onToggle, action, children }: PackRowProps) {
  const place = useRef<HTMLTableSectionElement>(null);
  // It stays below the heading of its list while its songs scroll by. The pack that closes can be above this one, so the row would jump away.
  useEffect(() => {
    if (isOpen) place.current?.scrollIntoView({ block: "nearest" });
  }, [isOpen]);
  return (
    <tbody ref={place} className="block scroll-mt-9">
      <TableRow
        row={row}
        layout={layout}
        expands
        isOpen={isOpen}
        onPress={onToggle}
        actions={action}
        className={cn("min-h-14", isOpen && "sticky top-9 z-10 rounded-none! bg-accent")}
      />
      {isOpen && (
        <tr className="block border-l-4 border-primary">
          <td className="block p-0">{children}</td>
        </tr>
      )}
    </tbody>
  );
}

/** What others say of a pack, below its name. A narrow row has only its event. */
function PackMarks({ facts: { event, tags, stepArtists } }: { facts: PackFacts }) {
  return (
    <>
      {event && <EventBadge {...event} />}
      {tags.map((tag) => (
        <Tag key={tag} className="hidden @3xl:inline-block">
          {tag}
        </Tag>
      ))}
      {stepArtists.length > 0 && (
        <span className="relative hidden min-w-0 truncate @3xl:block">
          <StepArtistLinks stepArtists={stepArtists} />
        </span>
      )}
    </>
  );
}

function sizeOf({ sizeBytes }: PackFacts): string {
  return sizeBytes === undefined ? "" : sizeText(sizeBytes);
}

function rounded(value: number): string {
  return value.toLocaleString("en", { maximumFractionDigits: 0 });
}

/** A number, and how it changed. */
function NumberOfSite({ number, of }: { number: PackNumber; of: PackNumbers }) {
  const found = of[number];
  if (!found) return null;
  const { heading, text } = NUMBERS[number];
  return (
    <span className="flex items-center gap-2">
      <span aria-hidden className="min-w-12 text-right tabular-nums">
        {rounded(found.value)}
      </span>
      <span className="sr-only">{text(found.value)}</span>
      <span className="flex-1">
        {found.byWeek && <WeeklyLine label={heading.replace("this", "each")} values={found.byWeek} />}
      </span>
    </span>
  );
}

/** Such as `24`, `7 of 24`, or what is missing. With the word, such as `24 songs`. */
function songsText({ songCount, isIncomplete, publishedSongCount }: PackFacts, hasWord = false): string {
  if (isIncomplete && (songCount === undefined || publishedSongCount === undefined)) return "Songs missing";
  if (songCount === undefined) return "";
  const all = isIncomplete ? (publishedSongCount ?? songCount) : songCount;
  const some = isIncomplete ? `${songCount.toLocaleString("en")} of ` : "";
  return some + (hasWord ? counted(all, "song") : all.toLocaleString("en"));
}

/** The way to the packs of an event, stronger while it is on. */
function EventBadge({ path, name, isOn }: NonNullable<PackFacts["event"]>) {
  return (
    <Link
      to="/discover"
      search={{ show: "packs", event: path }}
      title={isOn ? "This event is on now" : undefined}
      aria-label={isOn ? `${name}, on now` : undefined}
      className={cn(
        "relative max-w-full shrink-0 truncate rounded-sm border border-primary px-1 outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring",
        isOn ? "bg-primary text-primary-foreground" : "bg-card text-primary",
      )}
    >
      {name}
    </Link>
  );
}

export function StepArtistLinks({ stepArtists }: { stepArtists: StepArtistName[] }) {
  return stepArtists.map(({ path, name }, index) => (
    <Fragment key={path}>
      {index > 0 && ", "}
      <PacksLink search={{ artist: path }}>{name}</PacksLink>
    </Fragment>
  ));
}

/** The way to some packs in Discover, or to one that opens there. */
export function PacksLink({ search, children }: { search: DiscoverSearch; children: ReactNode }) {
  return (
    <Link
      to="/discover"
      search={{ show: "packs", ...search }}
      className="rounded-sm text-primary wrap-anywhere outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
    >
      {children}
    </Link>
  );
}

/** A word that sites use for a pack, as a small quiet mark. */
export function Tag({ children, className }: { children: string; className?: string }) {
  return (
    <span className={cn("inline-block shrink-0 rounded-sm bg-muted px-1 text-xs text-muted-foreground", className)}>
      {children}
    </span>
  );
}

const PICTURE = "h-9 w-23 shrink-0 rounded-sm";
const GROUNDS = ["bg-picture-1", "bg-picture-2", "bg-picture-3", "bg-picture-4", "bg-picture-5", "bg-picture-6"];

function Picture({ url, name }: { url: string; name: string }) {
  if (url !== "") return <img src={url} alt="" loading="lazy" className={cn(PICTURE, "object-cover")} />;
  const letters = (name.match(/[\p{L}\p{N}]+/gu) ?? [])
    .slice(0, 3)
    .map((word) => String.fromCodePoint(word.codePointAt(0) ?? 0))
    .join("");
  // The same name has the same ground each time.
  const sum = Array.from(name, (letter) => letter.codePointAt(0) ?? 0).reduce((total, code) => total + code, 0);
  return (
    <span
      aria-hidden
      className={cn(
        PICTURE,
        "grid place-items-center font-display text-lg text-foreground uppercase",
        GROUNDS[sum % GROUNDS.length],
      )}
    >
      {letters}
    </span>
  );
}
