import { isFieldSet } from "@bufbuild/protobuf";

import { counted } from "@/components/counted";
import { WeeklyLine } from "@/components/weekly-line";
import { siteOf } from "@/discover/format";
import { rankingName } from "@/discover/search";
import { useRankings, useSiteNames } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import { type RankingEntry, RankingEntrySchema } from "@/gen/api/grooverr/v1/ranking_entry_pb";

/** What a list of packs can show of the chosen ranking. Zero or false if no pack in it has that. */
export type Columns = {
  hasPlays: boolean;
  /** Of how many weeks the players are known. */
  weeks: number;
  /** The highest score, which fills the bar. */
  highest: number;
};

/** Only a wide list has room for them. The opened pack says the same in words. */
const COLUMNS = "hidden shrink-0 items-center gap-3 @4xl:flex";
const PLAYS = "w-14 text-right tabular-nums";
const COLUMN = "w-28";

/** The line of a pack or a song in one ranking. */
export function entryIn(
  ranking: string | undefined,
  { rankingEntries }: Pick<Publication, "rankingEntries">,
): RankingEntry | undefined {
  return rankingEntries.find(({ path }) => path.startsWith(`${ranking}/entries/`));
}

/** The plays in the time of the ranking, or else in the last week. Nothing if the site does not say. */
function playsOf(entry: RankingEntry): number | undefined {
  return isFieldSet(entry, RankingEntrySchema.field.playCount) ? entry.playCount : entry.weeklyPlayCounts.at(-1);
}

export function columnsOf(entries: readonly RankingEntry[]): Columns {
  return {
    hasPlays: entries.some((entry) => playsOf(entry) !== undefined),
    weeks: Math.max(0, ...entries.map(({ weeklyPlayerCounts }) => weeklyPlayerCounts.length)),
    highest: Math.max(0, ...entries.map(({ score }) => score)),
  };
}

export function PopularityHeadings({ hasPlays, weeks, highest }: Columns) {
  return (
    <span className={COLUMNS}>
      {hasPlays && <span className={PLAYS}>Plays</span>}
      {weeks > 0 && <span className={COLUMN}>Players, {weeks} weeks</span>}
      {highest > 0 && <span className={COLUMN}>Popularity</span>}
    </span>
  );
}

/** The plays, the line of players and the bar of the score. A pack without one of them keeps its place empty. */
export function PopularityOf({ entry, hasPlays, weeks, highest }: Columns & { entry: RankingEntry | undefined }) {
  const plays = entry && playsOf(entry);
  return (
    <span className={COLUMNS}>
      {hasPlays && (
        <span className={PLAYS}>
          {plays !== undefined && (
            <>
              {plays.toLocaleString("en")} <span className="sr-only">plays</span>
            </>
          )}
        </span>
      )}
      {weeks > 0 && (
        <span className={COLUMN}>
          {entry && <WeeklyLine label="Players each week" values={entry.weeklyPlayerCounts} />}
        </span>
      )}
      {highest > 0 && (
        <span className={COLUMN}>{entry && entry.score > 0 && <ScoreBar score={entry.score} highest={highest} />}</span>
      )}
    </span>
  );
}

function ScoreBar({ score, highest }: { score: number; highest: number }) {
  return (
    <svg
      viewBox="0 0 64 6"
      preserveAspectRatio="none"
      role="img"
      aria-label={`Score ${scoreText(score)}`}
      className="h-1.5 w-full"
    >
      <rect width="64" height="6" rx="3" className="fill-border" />
      <rect width={(score / highest) * 64} height="6" rx="3" className="fill-muted-foreground" />
    </svg>
  );
}

export function scoreText(score: number): string {
  return score.toLocaleString("en", { maximumFractionDigits: 2 });
}

/** What each site measures about a pack, in words. The numbers of two rankings cannot be added. */
export function PopularityLines({ entries }: { entries: RankingEntry[] }) {
  const { data } = useRankings();
  const nameOf = useSiteNames();
  return entries.map((entry) => {
    const [path = ""] = entry.path.split("/entries/");
    const ranking = data?.results.find((each) => each.path === path);
    if (!ranking) return null;
    return (
      <div key={entry.path} className="contents">
        <dt className="text-muted-foreground">{rankingName(ranking, nameOf(siteOf(path)))}</dt>
        <dd className="flex flex-wrap items-center gap-x-3 tabular-nums">
          {entryText(entry)}
          <span className="w-28">
            <WeeklyLine label="Players each week" values={entry.weeklyPlayerCounts} />
          </span>
        </dd>
      </div>
    );
  });
}

/** Such as `Place 3 · 905 plays · 129 players`. */
function entryText(entry: RankingEntry): string {
  const { playCount, playerCount, score } = RankingEntrySchema.field;
  return [
    `Place ${entry.position}`,
    isFieldSet(entry, playCount) && counted(entry.playCount, "play"),
    isFieldSet(entry, playerCount) && counted(entry.playerCount, "player"),
    isFieldSet(entry, score) && `score ${scoreText(entry.score)}`,
  ]
    .filter(Boolean)
    .join(" · ");
}
