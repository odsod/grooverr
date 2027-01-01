import { isFieldSet } from "@bufbuild/protobuf";
import { createColumnHelper } from "@tanstack/react-table";

import { known, UNKNOWN } from "@/charts/format";
import { MovementHint } from "@/charts/movement-hint";
import { DifficultyBars, type DifficultyBarsProps } from "@/components/difficulty-bars";
import type { Features } from "@/components/table/features";
import { type Chart_Stats, Chart_StatsSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { stepsIn } from "@/songs/songs";
import { type SongLine, useOpenSong } from "@/songs/use-open-song";

type Stat = {
  id: string;
  header: string;
  title?: string;
  /** The words around the range, in the line below the name. */
  words: (range: string) => string;
  valueOf: (stats: Chart_Stats) => number | undefined;
  format: (value: number) => string;
  /** A full bar: about one chart of twenty is above it. Without it, there are no bars. */
  top?: number;
  isExtra?: true;
};

const whole = (value: number) => value.toLocaleString("en");
const decimal = (value: number) => value.toFixed(1);
// Rounded down, because 11.96 is still an 11.
const rating = (value: number) => decimal(Math.floor(value * 10) / 10);

const count = (field: string, header: string, top: number, valueOf: (stats: Chart_Stats) => number): Stat => ({
  id: `stats.${field}`,
  header,
  top,
  valueOf,
  format: whole,
  words: (range) => `${range} ${header.toLowerCase()}`,
});

const STATS: Stat[] = [
  {
    id: "stats.movement_rating",
    header: "Plays like",
    valueOf: (stats) => (isFieldSet(stats, Chart_StatsSchema.field.movementRating) ? stats.movementRating : undefined),
    format: rating,
    words: (range) => `plays like ${range}`,
  },
  {
    id: "stats.mean_notes_per_second",
    header: "Average",
    title: "The notes per second on average, from the first step to the last",
    top: 8,
    valueOf: (stats) =>
      isFieldSet(stats, Chart_StatsSchema.field.meanNotesPerSecond) ? stats.meanNotesPerSecond : undefined,
    format: decimal,
    words: (range) => `average ${range}`,
  },
  {
    id: "stats.peak_notes_per_second",
    header: "Peak",
    title: "The most notes in one second",
    top: 14,
    valueOf: ({ peakNotesPerSecond }) => peakNotesPerSecond,
    format: decimal,
    words: (range) => `peak ${range}`,
  },
  { ...count("step_count", "Steps", 1200, ({ stepCount }) => stepCount), isExtra: true },
  { ...count("crossover_count", "Crossovers", 30, ({ crossoverCount }) => crossoverCount), isExtra: true },
  { ...count("jump_count", "Jumps", 100, ({ jumpCount }) => jumpCount), isExtra: true },
  {
    ...count("timed_stream_measure_count", "Stream", 50, ({ timedStreamMeasureCount }) => timedStreamMeasureCount),
    title: "Measures of stream",
    words: (range) => `${range} measures of stream`,
    isExtra: true,
  },
];

/** The numbers of the charts of a song, from all its difficulties. */
export function statColumns() {
  const helper = createColumnHelper<Features, SongLine>();
  return helper.columns(
    STATS.map(({ id, header, title, words, valueOf, format, top, isExtra }) => {
      const valuesOf = ({ song, charts }: SongLine) =>
        charts.flatMap((chart) => {
          const difficulty = stepsIn(song, chart)?.difficulty;
          const value = chart.stats && valueOf(chart.stats);
          return difficulty === undefined || value === undefined ? [] : [{ difficulty, value }];
        });
      const rangeOf = (line: SongLine) => {
        const values = valuesOf(line).map(({ value }) => value);
        // A song without steps has no numbers at all.
        if (values.length === 0) return line.charts.length > 0 ? UNKNOWN : "";
        const [low, high] = [format(Math.min(...values)), format(Math.max(...values))];
        return low === high ? low : `${low}–${high}`;
      };
      return helper.accessor(rangeOf, {
        id,
        header,
        meta: {
          width: top === undefined ? 7 : 8.5,
          align: "right",
          ...(title !== undefined && { title }),
          ...(id === "stats.movement_rating" && { hint: <MovementHint /> }),
          ...(isExtra && { isExtra }),
          words: (line) => known(rangeOf(line), words(rangeOf(line))),
        },
        cell: ({ row, getValue }) =>
          top !== undefined ? (
            <StatBars
              line={row.original}
              name={header}
              values={valuesOf(row.original)}
              top={top}
              format={format}
              range={getValue()}
            />
          ) : (
            getValue()
          ),
      });
    }),
  );
}

/** The bars are above the press of the row, for their title, so they open the song too. */
function StatBars({ line, ...bars }: { line: SongLine } & Omit<DifficultyBarsProps, "onPress">) {
  return <DifficultyBars {...bars} onPress={useOpenSong(line)} />;
}
