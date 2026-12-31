import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { cn } from "cn";
import { TrendingUpIcon } from "lucide-react";

import { lengthText, UNKNOWN } from "@/charts/format";
import { Score_Type, ScoreSchema } from "@/gen/api/grooverr/v1/score_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { gradeText } from "@/scores/grade";
import type { Play, Win } from "@/scores/progress";

const STYLES = new Map([
  [StepsType.DANCE_SINGLE, "Singles"],
  [StepsType.DANCE_DOUBLE, "Doubles"],
]);

/** The columns, from the narrowest page that has room for them. */
const STYLE = "hidden w-20 shrink-0 @lg:block";
const GRADE = "hidden w-14 shrink-0 text-center @2xl:block";
const SCORE = "w-18 shrink-0 text-right whitespace-nowrap tabular-nums";
const EX = "hidden w-18 shrink-0 text-right whitespace-nowrap tabular-nums @2xl:block";
const MISSES = "hidden w-14 shrink-0 text-right tabular-nums @2xl:block";
const TIME = "w-11 shrink-0 text-right tabular-nums";

/** The names of the columns, if they all show. */
export function ScoreColumns() {
  return (
    <div aria-hidden className="hidden h-7 items-center gap-3 border-b px-3 text-xs text-muted-foreground @2xl:flex">
      <span className="w-7 shrink-0 text-center">Level</span>
      <span className="flex-1">Song</span>
      <span className={STYLE}>Style</span>
      <span className={GRADE}>Grade</span>
      <span className={SCORE}>Score</span>
      <span className={EX}>EX score</span>
      <span className={MISSES}>Misses</span>
      <span className={TIME}>Time</span>
    </div>
  );
}

type ScoreRowProps = Play & { open: string | undefined; onOpen: (chart: string) => void };

/** One play. A press opens its chart, if the library has it. */
export function ScoreRow({ score, win, open, onOpen }: ScoreRowProps) {
  const chart = score.played.case === "chart" ? score.played.value : undefined;
  const style = chart === undefined ? undefined : (STYLES.get(score.stepsType) ?? "Other steps");
  const misses = score.judgments?.missCount;
  const time = score.playTime && timestampDate(score.playTime);
  return (
    <li className="[content-visibility:auto]">
      <button
        type="button"
        disabled={chart === undefined}
        aria-current={chart !== undefined && chart === open}
        onClick={() => chart !== undefined && onOpen(chart)}
        className="wheel flex min-h-12 w-full cursor-pointer items-center gap-3 border-b px-3 text-left outline-none hover:bg-muted focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring disabled:cursor-default disabled:hover:bg-transparent aria-[current=true]:bg-accent"
      >
        <span className="w-7 shrink-0 text-center font-display text-lg tabular-nums">{score.level || UNKNOWN}</span>
        <span className="min-w-0 flex-1">
          <span className={cn("block truncate", score.displayName ? "font-medium" : "text-muted-foreground")}>
            {score.displayName ||
              (score.type === Score_Type.COURSE ? "A course that is gone" : "A song that is not in the library")}
          </span>
          <span className="block truncate text-xs text-muted-foreground tabular-nums @2xl:hidden">
            {style && <span className="@lg:hidden">{style} · </span>}
            {score.passed && `${gradeText(score.grade)} · `}
            {misses ?? UNKNOWN} {misses === 1 ? "miss" : "misses"}
          </span>
          {win && (
            <span className="flex items-center gap-1 text-xs text-primary">
              <TrendingUpIcon className="size-3.5" />
              {describe(win)}
            </span>
          )}
        </span>
        {score.musicRate !== 1 && (
          <span className="text-muted-foreground tabular-nums">{Number(score.musicRate.toFixed(2))}x</span>
        )}
        <span className={STYLE}>
          {style && (
            <span
              className={cn(
                "rounded-sm border px-1.5 font-display text-xs whitespace-nowrap",
                style !== "Singles" && "border-primary",
              )}
            >
              {style}
            </span>
          )}
        </span>
        <span className={cn(GRADE, "font-display")}>{gradeText(score.grade)}</span>
        <span className={cn(SCORE, !score.passed && "text-destructive")}>
          {score.passed ? `${score.scorePercent.toFixed(2)} %` : "Failed"}
          {isFieldSet(score, ScoreSchema.field.failOffsetSeconds) && (
            <span className="block text-xs text-muted-foreground">
              at {lengthText(Math.floor(score.failOffsetSeconds))}
            </span>
          )}
        </span>
        {/* The score of a part of a song says little. */}
        <span className={cn(EX, "text-muted-foreground")}>
          {score.passed && `${score.exScorePercent.toFixed(2)} %`}
        </span>
        <span className={cn(MISSES, "text-muted-foreground")}>{misses ?? UNKNOWN}</span>
        <time dateTime={time?.toISOString()} className={cn(TIME, "text-muted-foreground")}>
          {time?.toLocaleTimeString("sv", { timeStyle: "short" })}
        </time>
      </button>
    </li>
  );
}

function describe(win: Win): string {
  if (win.type === "new level") return `First pass at level ${win.level}`;
  return win.type === "best" ? `New best, +${win.by.toFixed(2)}` : "First pass";
}
