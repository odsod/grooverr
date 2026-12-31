import { timestampDate } from "@bufbuild/protobuf/wkt";
import { cn } from "cn";
import { TrendingUpIcon } from "lucide-react";

import { UNKNOWN } from "@/charts/format";
import { Score_Type } from "@/gen/api/grooverr/v1/score_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import type { Play } from "@/scores/progress";

const STYLES = new Map([
  [StepsType.DANCE_SINGLE, "Singles"],
  [StepsType.DANCE_DOUBLE, "Doubles"],
]);

type ScoreRowProps = Play & { open: string | undefined; onOpen: (chart: string) => void };

/** One play. A press opens its chart, if the library has it. */
export function ScoreRow({ score, win, open, onOpen }: ScoreRowProps) {
  const chart = score.played.case === "chart" ? score.played.value : undefined;
  const style = chart === undefined ? undefined : (STYLES.get(score.stepsType) ?? "Other steps");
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
          {style && <span className="block text-xs text-muted-foreground sm:hidden">{style}</span>}
          {win && (
            <span className="flex items-center gap-1 text-xs text-primary">
              <TrendingUpIcon className="size-3.5" />
              {win.type === "best" ? `New best, +${win.by.toFixed(2)}` : "First pass"}
            </span>
          )}
        </span>
        {score.musicRate !== 1 && (
          <span className="text-muted-foreground tabular-nums">{Number(score.musicRate.toFixed(2))}x</span>
        )}
        {/* These have a fixed width, so that they are columns. */}
        <span className="w-20 shrink-0 max-sm:hidden">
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
        <span
          className={cn("w-18 shrink-0 text-right whitespace-nowrap tabular-nums", !score.passed && "text-destructive")}
        >
          {score.passed ? `${score.scorePercent.toFixed(2)} %` : "Failed"}
        </span>
        <time dateTime={time?.toISOString()} className="w-11 shrink-0 text-right text-muted-foreground tabular-nums">
          {time?.toLocaleTimeString("sv", { timeStyle: "short" })}
        </time>
      </button>
    </li>
  );
}
