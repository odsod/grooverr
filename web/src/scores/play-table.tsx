import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { createColumnHelper } from "@tanstack/react-table";
import { cn } from "cn";
import { TrendingUpIcon } from "lucide-react";

import { lengthText, UNKNOWN } from "@/charts/format";
import { TableSection } from "@/components/list-section";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { type Play, Play_Type, PlaySchema } from "@/gen/api/grooverr/v1/play_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { gradeText } from "@/scores/grade";
import { byDay, type PlayWithWin, sumUp, type Win } from "@/scores/progress";

const STYLES = new Map([
  [StepsType.DANCE_SINGLE, "Singles"],
  [StepsType.DANCE_DOUBLE, "Doubles"],
]);

const helper = createColumnHelper<Features, PlayWithWin>();

/** The score of a part of a song says little. */
const percent = (play: Play, value: number) => (play.passed ? `${value.toFixed(2)} %` : "");

const COLUMNS = helper.columns([
  helper.accessor(({ play }) => String(play.level || UNKNOWN), {
    id: "level",
    header: "Level",
    enableHiding: false,
    meta: { width: 2 },
    cell: ({ getValue }) => <span className="block text-center font-display text-lg tabular-nums">{getValue()}</span>,
  }),
  helper.accessor(nameOf, {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: {
      width: 8,
      isName: true,
      // The speed of the music, if it is not that of the song.
      words: ({ play }) => (play.musicRate === 1 ? "" : `${Number(play.musicRate.toFixed(2))}x`),
      below: ({ win }) =>
        win && (
          <span className="flex shrink-0 items-center gap-1 text-primary">
            <TrendingUpIcon className="size-3.5" />
            {describe(win)}
          </span>
        ),
    },
    cell: ({ row, getValue }) => (
      <span className={cn(!row.original.play.displayName && "font-normal text-muted-foreground")}>{getValue()}</span>
    ),
  }),
  helper.accessor(scoreOf, {
    id: "score_percent",
    header: "Score",
    meta: { width: 4.5, align: "right", words: scoreOf },
    cell: ({ row, getValue }) => {
      const { play } = row.original;
      return (
        <span className={cn(!play.passed && "text-destructive")}>
          {getValue()}
          {isFieldSet(play, PlaySchema.field.failOffsetSeconds) && (
            <span className="block text-xs text-muted-foreground">
              at {lengthText(Math.floor(play.failOffsetSeconds))}
            </span>
          )}
        </span>
      );
    },
  }),
  helper.accessor(({ play }) => gradeText(play.grade), {
    id: "grade",
    header: "Grade",
    meta: { width: 3.5, align: "right", words: ({ play }) => (play.passed ? gradeText(play.grade) : "") },
    cell: ({ getValue }) => <span className="font-display">{getValue()}</span>,
  }),
  helper.accessor(({ play }) => percent(play, play.exScorePercent), {
    id: "ex_score_percent",
    header: "EX score",
    meta: {
      width: 4.5,
      align: "right",
      words: ({ play }) => (play.passed ? `${percent(play, play.exScorePercent)} EX` : ""),
    },
  }),
  helper.accessor(({ play }) => String(play.judgments?.missCount ?? UNKNOWN), {
    id: "judgments.miss_count",
    header: "Misses",
    meta: {
      width: 3.5,
      align: "right",
      words: ({ play: { judgments } }) =>
        judgments ? `${judgments.missCount} ${judgments.missCount === 1 ? "miss" : "misses"}` : "",
    },
  }),
  helper.accessor(styleOf, {
    id: "steps_type",
    header: "Style",
    meta: { width: 5.5, words: styleOf },
    cell: ({ getValue }) =>
      getValue() && (
        <span
          className={cn(
            "rounded-sm border px-1.5 font-display text-xs whitespace-nowrap",
            getValue() !== "Singles" && "border-primary",
          )}
        >
          {getValue()}
        </span>
      ),
  }),
  helper.accessor(timeOf, {
    id: "play_time",
    header: "Time",
    meta: { width: 2.75, align: "right", words: timeOf },
    cell: ({ row, getValue }) => {
      const { playTime } = row.original.play;
      return <time dateTime={playTime && timestampDate(playTime).toISOString()}>{getValue()}</time>;
    },
  }),
  helper.accessor(({ play }) => percent(play, play.hardExScorePercent), {
    id: "hard_ex_score_percent",
    header: "Hard EX",
    meta: {
      width: 4.5,
      align: "right",
      isExtra: true,
      words: ({ play }) => (play.passed ? `${percent(play, play.hardExScorePercent)} hard EX` : ""),
    },
  }),
]);

type PlayTableProps = {
  plays: PlayWithWin[];
  /** The path of the open chart. */
  open: string | undefined;
  onOpen: (chart: string) => void;
};

/** Plays below their days. A press opens the chart, if the library has it. */
export function PlayTable({ plays, open, onOpen }: PlayTableProps) {
  const { table, layout, menu, measure } = useColumns({
    kind: "plays",
    columns: COLUMNS,
    rows: plays,
    getRowId: ({ play }) => play.path,
    actions: 0,
  });
  return (
    <Table ref={measure} aria-label="Plays">
      <TableHeading table={table} layout={layout} menu={menu} />
      {byDay(plays).map(({ day, plays: ofDay }) => (
        <TableSection key={day} name={day} note={sumUp(ofDay)}>
          {ofDay.map(({ play: { path, played } }) => {
            const chart = played.case === "chart" ? played.value : undefined;
            return (
              <TableRow
                key={path}
                row={table.getRow(path)}
                layout={layout}
                isOpen={chart !== undefined && chart === open}
                onPress={chart === undefined ? undefined : () => onOpen(chart)}
                isFixed
                className="[content-visibility:auto]"
              />
            );
          })}
        </TableSection>
      ))}
    </Table>
  );
}

function nameOf({ play }: PlayWithWin): string {
  if (play.displayName) return play.displayName;
  return play.type === Play_Type.COURSE ? "A course that is gone" : "A song that is not in the library";
}

function scoreOf({ play }: PlayWithWin): string {
  return percent(play, play.scorePercent) || "Failed";
}

function styleOf({ play }: PlayWithWin): string {
  return play.played.case === "chart" ? (STYLES.get(play.stepsType) ?? "Other steps") : "";
}

function timeOf({ play: { playTime } }: PlayWithWin): string {
  return playTime ? timestampDate(playTime).toLocaleTimeString("sv", { timeStyle: "short" }) : "";
}

function describe(win: Win): string {
  if (win.type === "new level") return `First pass at level ${win.level}`;
  return win.type === "best" ? `New best, +${win.by.toFixed(2)}` : "First pass";
}
