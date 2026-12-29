import { isFieldSet } from "@bufbuild/protobuf";

import { type Chart, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";

/** What we show for a value that is not known. It is not the same as zero. */
export const UNKNOWN = "–";

/** Such as `1:54`. */
export function formatLength(chart: Chart): string {
  if (!isFieldSet(chart, ChartSchema.field.lengthSeconds)) return UNKNOWN;
  return lengthText(chart.lengthSeconds);
}

export function lengthText(seconds: number): string {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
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
