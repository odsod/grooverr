import { WeeklyLine } from "@/components/weekly-line";
import type { Offer } from "@/discover/offer";

/** What a list of packs can show of their popularity. Zero if no pack in it has that. */
type Columns = {
  /** Of how many weeks the players are known. */
  weeks: number;
  /** The highest score, which fills the bar. */
  highest: number;
};

type Numbers = Pick<Offer, "weeklyPlayerCounts" | "score">;

/** Only a computer has room for them. A phone shows the name, the facts and Get. */
const COLUMNS = "hidden shrink-0 items-center gap-3 md:flex";
const COLUMN = "w-28";

export function columnsOf(offers: readonly Numbers[]): Columns {
  return {
    weeks: Math.max(0, ...offers.map(({ weeklyPlayerCounts }) => weeklyPlayerCounts.length)),
    highest: Math.max(0, ...offers.map(({ score }) => score)),
  };
}

/** The names of the columns, once above the rows. Each line and bar says its own to a person who hears the page. */
export function PopularityHeadings({ weeks, highest }: Columns) {
  if (weeks === 0 && highest === 0) return null;
  return (
    <div aria-hidden className="hidden justify-end gap-3 border-b px-3 py-1 text-xs text-muted-foreground md:flex">
      <span className={COLUMNS}>
        {weeks > 0 && <span className={COLUMN}>Players, {weeks} weeks</span>}
        {highest > 0 && <span className={COLUMN}>Popularity</span>}
      </span>
      {/* The place of Get. */}
      <span className="w-32 shrink-0" />
    </div>
  );
}

/** The line of players and the bar of the score. A pack without one of them keeps its place empty. */
export function PopularityOf({ offer, weeks, highest }: Columns & { offer: Numbers }) {
  if (weeks === 0 && highest === 0) return null;
  const { weeklyPlayerCounts, score } = offer;
  return (
    <span className={COLUMNS}>
      {weeks > 0 && (
        <span className={COLUMN}>
          <WeeklyLine label="Players each week" values={weeklyPlayerCounts} />
        </span>
      )}
      {highest > 0 && <span className={COLUMN}>{score > 0 && <ScoreBar score={score} highest={highest} />}</span>}
    </span>
  );
}

function ScoreBar({ score, highest }: { score: number; highest: number }) {
  return (
    <svg
      viewBox="0 0 64 6"
      preserveAspectRatio="none"
      role="img"
      aria-label={`Score ${score.toLocaleString("en", { maximumFractionDigits: 2 })}`}
      className="h-1.5 w-full"
    >
      <rect width="64" height="6" rx="3" className="fill-border" />
      <rect width={(score / highest) * 64} height="6" rx="3" className="fill-muted-foreground" />
    </svg>
  );
}
