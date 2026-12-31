import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { ChevronRightIcon } from "lucide-react";
import { Fragment, type ReactNode, useEffect, useRef } from "react";

import { LevelBars, levelsText } from "@/components/level-bars";
import { OPEN, ROW } from "@/components/row";
import { WeeklyLine } from "@/components/weekly-line";
import type { DiscoverSearch } from "@/discover/search";
import type { LevelCount } from "@/gen/api/grooverr/v1/level_count_pb";
import type { LevelRange } from "@/songs/levels";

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
  weeklyPlays?: number | undefined;
  /** Each week, oldest first. */
  playsByWeek: number[];
  playersByWeek: number[];
  year?: number | undefined;
};

/** The columns of a wide list. A narrow one has the most important of them below the name, and the opened pack says the rest. */
const SONGS = "hidden w-20 shrink-0 text-right tabular-nums @xl:block";
const LEVELS = "hidden w-40 shrink-0 @xl:flex";
const PLAYS = "hidden w-28 shrink-0 items-center gap-2 @5xl:flex";
const PLAYERS = "hidden w-28 shrink-0 items-center gap-2";
const YEAR = "hidden w-10 shrink-0 text-right tabular-nums @5xl:block";
const ACTION = "relative ml-auto flex shrink-0 justify-end @xl:w-32";

/** Without the plays, there is room for the players sooner. */
function playersFrom(hasPlays: boolean) {
  return hasPlays ? "@6xl:flex" : "@5xl:flex";
}

/** The names of the columns. The list around it is a `@container`, because the room of the list decides, and not the window. */
export function PackHeadings({ hasPlays = true }: { hasPlays?: boolean }) {
  return (
    <div aria-hidden className="hidden h-7 items-center gap-3 border-b px-3 text-xs text-muted-foreground @xl:flex">
      <span className="flex-1">Pack</span>
      <span className={SONGS}>Songs</span>
      <span className={LEVELS}>Levels</span>
      {hasPlays && <span className={PLAYS}>Plays this week</span>}
      <span className={cn(PLAYERS, playersFrom(hasPlays))}>Players this week</span>
      <span className={YEAR}>Year</span>
      <span className={ACTION} />
    </div>
  );
}

type PackRowProps = {
  facts: PackFacts;
  /** The levels that a person looks for. */
  levels?: LevelRange;
  /** The address of its picture, or empty if it has none. Not set in a list without pictures. */
  picture?: string;
  /** Not in Library, where they look like those of the person. */
  hasPlays?: boolean;
  isOpen: boolean;
  onToggle: () => void;
  /** What a person can do with it. */
  action: ReactNode;
  /** What shows below it when it is open. */
  children: ReactNode;
};

/** A pack, the same in Library and in all of Discover. */
export function PackRow({
  facts,
  levels = {},
  picture,
  hasPlays = true,
  isOpen,
  onToggle,
  action,
  children,
}: PackRowProps) {
  const { name, event, tags, stepArtists, weeklyPlays, playsByWeek, playersByWeek, year } = facts;
  const range = levelsText(facts.levels);
  const row = useRef<HTMLLIElement>(null);
  // It stays below the heading of its list while its songs scroll by. The pack that closes can be above this one, so the row would jump away.
  useEffect(() => {
    if (isOpen) row.current?.scrollIntoView({ block: "nearest" });
  }, [isOpen]);
  return (
    <li ref={row} className="scroll-mt-9">
      <div
        className={cn(
          ROW,
          "flex-wrap gap-2 @xl:flex-nowrap @xl:gap-3",
          isOpen && "sticky top-9 z-10 rounded-none bg-accent",
        )}
      >
        <ChevronRightIcon className={cn("size-4 shrink-0 transition-transform", isOpen && "rotate-90")} />
        {picture !== undefined && <Picture url={picture} name={name} />}
        <div className="min-w-36 flex-1">
          <button type="button" aria-expanded={isOpen} onClick={onToggle} className={cn(OPEN, "block w-full")}>
            {/* Many names in a series start the same, so a phone shows two lines. */}
            <span className="line-clamp-2 leading-tight font-medium wrap-anywhere @xl:line-clamp-1">{name}</span>
          </button>
          <div className="mt-0.5 flex items-center gap-1 overflow-hidden text-xs text-muted-foreground @xl:gap-1.5">
            {event && <EventBadge {...event} />}
            <span className="truncate tabular-nums @xl:hidden">
              <SongCount facts={facts} />
              {range !== "" && ` · ${range}`}
            </span>
            {tags.map((tag) => (
              <Tag key={tag} className="hidden @xl:inline-block">
                {tag}
              </Tag>
            ))}
            <span className="relative hidden min-w-0 truncate @xl:block">
              <StepArtistLinks stepArtists={stepArtists} />
            </span>
          </div>
        </div>
        <span className={SONGS}>
          <SongCount facts={facts} />
        </span>
        <span className={LEVELS}>
          <LevelBars levels={facts.levels} {...levels} />
        </span>
        {hasPlays && (
          <span className={PLAYS}>
            <Weekly name="Plays" now={weeklyPlays} byWeek={playsByWeek} />
          </span>
        )}
        <span className={cn(PLAYERS, playersFrom(hasPlays))}>
          <Weekly name="Players" now={playersByWeek.at(-1)} byWeek={playersByWeek} />
        </span>
        <span className={YEAR}>{year}</span>
        <span className={ACTION}>{action}</span>
      </div>
      {isOpen && <div className="border-l-4 border-primary">{children}</div>}
    </li>
  );
}

/** The number of this week, and how it changed. */
function Weekly({ name, now, byWeek }: { name: string; now: number | undefined; byWeek: number[] }) {
  if (now === undefined) return null;
  return (
    <>
      <span className="w-12 text-right tabular-nums">
        {now.toLocaleString("en")} <span className="sr-only">{name.toLowerCase()} this week</span>
      </span>
      <span className="flex-1">
        <WeeklyLine label={`${name} each week`} values={byWeek} />
      </span>
    </>
  );
}

/** Such as `24 songs`, or what is missing. A wide row has the word in the name of its column. */
function SongCount({ facts: { songCount, isIncomplete, publishedSongCount } }: { facts: PackFacts }) {
  if (isIncomplete && (songCount === undefined || publishedSongCount === undefined)) return "Songs missing";
  if (songCount === undefined) return null;
  const all = isIncomplete ? publishedSongCount : songCount;
  return (
    <>
      {isIncomplete && `${songCount.toLocaleString("en")} of `}
      {all?.toLocaleString("en")}
      <span className="@xl:sr-only"> {all === 1 ? "song" : "songs"}</span>
    </>
  );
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
