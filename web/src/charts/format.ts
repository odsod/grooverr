import { isFieldSet } from "@bufbuild/protobuf";

import { type Chart, Chart_StatsSchema, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";

/** What we show for a value that is not known. It is not the same as zero. */
export const UNKNOWN = "–";

/** Words for the line below a name, where a dash would say nothing. */
export function known(text: string, words: string): string {
  return text === UNKNOWN || text === "" ? "" : words;
}

/** Such as `1:54`. */
export function formatLength(chart: Chart): string {
  if (!isFieldSet(chart, ChartSchema.field.lengthSeconds)) return UNKNOWN;
  return lengthText(chart.lengthSeconds);
}

export function lengthText(seconds: number): string {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** What the chart plays like, such as `11.4`. Rounded down, because 11.96 is still an 11. */
export function formatMovement({ stats }: Chart): string {
  if (!stats || !isFieldSet(stats, Chart_StatsSchema.field.movementRating)) return UNKNOWN;
  return (Math.floor(stats.movementRating * 10) / 10).toFixed(1);
}

/** The notes per second on average, such as `4.4`. */
export function formatMean({ stats }: Chart): string {
  if (!stats || !isFieldSet(stats, Chart_StatsSchema.field.meanNotesPerSecond)) return UNKNOWN;
  return stats.meanNotesPerSecond.toFixed(1);
}

/** Such as `150` or `75-150`. */
export function formatBpm(chart: Chart): string {
  if (!isFieldSet(chart, ChartSchema.field.minBpm)) return UNKNOWN;
  return bpmText(chart);
}

export function bpmText({ minBpm, maxBpm }: Pick<Chart, "minBpm" | "maxBpm">): string {
  const [min, max] = [Math.round(minBpm), Math.round(maxBpm)];
  return min === max ? String(min) : `${min}-${max}`;
}
