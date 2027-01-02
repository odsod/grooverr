import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { createColumnHelper } from "@tanstack/react-table";
import { cn } from "cn";
import { CloudIcon, TrendingUpIcon } from "lucide-react";

import { lengthText, UNKNOWN } from "@/charts/format";
import { TableSection } from "@/components/list-section";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { useSiteNames } from "@/discover/use-catalogue";
import { type Play, Play_Type, PlaySchema } from "@/gen/api/grooverr/v1/play_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { gradeText } from "@/scores/grade";
import { firstRows, type PlayWithWin, type Win } from "@/scores/progress";
import { sourcesOf, useSourceName } from "@/scores/source";
import type { Opened } from "@/songs/open-search";

const STYLES = new Map([
  [StepsType.DANCE_SINGLE, "Singles"],
  [StepsType.DANCE_DOUBLE, "Doubles"],
]);

const helper = createColumnHelper<Features, PlayWithWin>();

/** A site can have a play without saying if it was passed. */
const isFailed = (play: Play) => isFieldSet(play, PlaySchema.field.passed) && !play.passed;

/** The score of a part of a song says little. */
function percent(play: Play, field: "scorePercent" | "exScorePercent" | "hardExScorePercent"): string {
  return isFailed(play) || !isFieldSet(play, PlaySchema.field[field]) ? "" : `${play[field].toFixed(2)} %`;
}

/** The same with the name of the score. */
function namedPercent(play: Play, field: "exScorePercent" | "hardExScorePercent", name: string): string {
  const text = percent(play, field);
  return text && `${text} ${name}`;
}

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
      words: ({ play }) =>
        !isFieldSet(play, PlaySchema.field.musicRate) || play.musicRate === 1
          ? ""
          : `${Number(play.musicRate.toFixed(2))}x`,
      below: ({ play, win }) => {
        const received = !play.games.length && play.receiveTime;
        const alsoOn = play.games.length ? play.sites[0] : undefined;
        if (!received && !alsoOn && !win) return undefined;
        return (
          <>
            {received && <Received play={play} at={timestampDate(received)} />}
            {win && (
              <span className="flex shrink-0 items-center gap-1 text-primary">
                <TrendingUpIcon className="size-3.5" />
                {describe(win)}
              </span>
            )}
            {alsoOn !== undefined && <AlsoOn site={alsoOn} />}
          </>
        );
      },
    },
    cell: ({ row, getValue }) => (
      <span className={cn(row.original.play.played.case !== "chart" && "font-normal text-muted-foreground")}>
        {getValue()}
      </span>
    ),
  }),
  helper.accessor(scoreOf, {
    id: "score_percent",
    header: "Score",
    meta: { width: 4.5, align: "right", words: scoreOf },
    cell: ({ row, getValue }) => {
      const { play } = row.original;
      return (
        <span className={cn(isFailed(play) && "text-destructive")}>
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
    meta: { width: 3.5, align: "right", words: ({ play }) => (isFailed(play) ? "" : gradeText(play.grade)) },
    cell: ({ getValue }) => <span className="font-display">{getValue()}</span>,
  }),
  helper.accessor(({ play }) => percent(play, "exScorePercent"), {
    id: "ex_score_percent",
    header: "EX score",
    meta: {
      width: 4.5,
      align: "right",
      words: ({ play }) => namedPercent(play, "exScorePercent", "EX"),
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
      return playTime && <time dateTime={timestampDate(playTime).toISOString()}>{getValue()}</time>;
    },
  }),
  helper.accessor(({ play }) => percent(play, "hardExScorePercent"), {
    id: "hard_ex_score_percent",
    header: "Hard EX",
    meta: {
      width: 4.5,
      align: "right",
      isExtra: true,
      words: ({ play }) => namedPercent(play, "hardExScorePercent", "hard EX"),
    },
  }),
  helper.accessor(({ play }) => sourcesOf(play).join(), {
    id: "source",
    header: "Source",
    meta: { width: 8, isExtra: true },
    cell: ({ row }) => <SourceNames play={row.original.play} />,
  }),
]);

type PlayTableProps = {
  plays: PlayWithWin[];
  /** How many of them show. */
  count: number;
  /** The path of the open chart. */
  open: string | undefined;
  onOpen: (next: Opened) => void;
};

/** Plays below their days. A press opens the chart, if the library has it. */
export function PlayTable({ plays, count, open, onOpen }: PlayTableProps) {
  const { table, layout, menu, measure } = useColumns({
    kind: "plays",
    columns: COLUMNS,
    rows: plays.slice(0, count),
    getRowId: ({ play }) => play.path,
    actions: 0,
  });
  return (
    <Table ref={measure} aria-label="Plays">
      <TableHeading table={table} layout={layout} menu={menu} />
      {firstRows(plays, count).map(({ day, plays: ofDay, note }) => (
        <TableSection key={day} name={day} note={note}>
          {ofDay.map(({ play: { path, played, song } }) => {
            const chart = played.case === "chart" ? played.value : undefined;
            return (
              <TableRow
                key={path}
                row={table.getRow(path)}
                layout={layout}
                isOpen={chart !== undefined && chart === open}
                onPress={chart === undefined ? undefined : () => onOpen({ chart, song })}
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
  return play.type === Play_Type.COURSE ? "A course that Grooverr does not know" : "A song that is not in the library";
}

function scoreOf({ play }: PlayWithWin): string {
  return isFailed(play) ? "Failed" : percent(play, "scorePercent");
}

function styleOf({ play }: PlayWithWin): string {
  return play.played.case === "chart" ? (STYLES.get(play.stepsType) ?? "Other steps") : "";
}

function timeOf({ play: { playTime } }: PlayWithWin): string {
  return playTime ? timestampDate(playTime).toLocaleTimeString("sv", { timeStyle: "short" }) : "";
}

/** The games and sites that have it. */
function SourceNames({ play }: { play: Play }) {
  const sourceName = useSourceName();
  const names = sourcesOf(play).map(sourceName).join(", ");
  return (
    <span className="block truncate" title={names}>
      {names}
    </span>
  );
}

/** The game saved it, and sent it to a site. */
function AlsoOn({ site }: { site: string }) {
  const text = `Also on ${useSiteNames()(site)}`;
  return (
    <span title={text} className="shrink-0">
      <CloudIcon aria-label={text} className="size-3.5" />
    </span>
  );
}

/** The time is that of the site, and not when somebody danced it. So it is not in the column of the times. */
function Received({ play, at }: { play: Play; at: Date }) {
  const site = useSiteNames()(play.sites[0] ?? "");
  return (
    <span className="truncate">
      {site} received it at{" "}
      <time dateTime={at.toISOString()} className="tabular-nums">
        {at.toLocaleTimeString("sv", { timeStyle: "short" })}
      </time>
    </span>
  );
}

function describe(win: Win): string {
  if (win.type === "new level") return `First pass at level ${win.level}`;
  return win.type === "best" ? `New best, +${win.by.toFixed(2)}` : "First pass";
}
