import { isFieldSet } from "@bufbuild/protobuf";

import { type Chart, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";

/** What we show for a value that is not known. It is not the same as zero. */
export const UNKNOWN = "–";

/** Such as `1:54`. */
export function formatLength(chart: Chart): string {
  if (!isFieldSet(chart, ChartSchema.field.lengthSeconds)) return UNKNOWN;
  const seconds = chart.lengthSeconds;
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Such as `150` or `75-150`. */
export function formatBpm(chart: Chart): string {
  if (!isFieldSet(chart, ChartSchema.field.minBpm)) return UNKNOWN;
  const [min, max] = [Math.round(chart.minBpm), Math.round(chart.maxBpm)];
  return min === max ? String(min) : `${min}-${max}`;
}
