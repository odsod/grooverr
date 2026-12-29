/** What the address of the list says: which charts, and which one is open. */
export type ChartSearch = {
  q?: string | undefined;
  min?: number | undefined;
  max?: number | undefined;
  chart?: string | undefined;
};

const HIGHEST_LEVEL = 99;

/** Reads the address. What makes no sense in it is left out. */
export function readChartSearch(search: Record<string, unknown>): ChartSearch {
  const { q, chart } = search;
  const min = readLevel(search.min);
  const max = readLevel(search.max);
  return {
    // The router reads `?q=303` as a number.
    ...((typeof q === "string" || typeof q === "number") && q !== "" && { q: String(q) }),
    ...(min !== undefined && { min }),
    ...(max !== undefined && { max }),
    ...(typeof chart === "string" && { chart }),
  };
}

/** A level that somebody typed, or nothing if it is none. */
export function readLevel(value: unknown): number | undefined {
  const level = value === "" || value === null ? Number.NaN : Number(value);
  return Number.isInteger(level) && level >= 0 && level <= HIGHEST_LEVEL ? level : undefined;
}

/** The charts for one pad that fit the search, as the `filter` of ListCharts. */
export function chartFilter({ q, min, max }: ChartSearch): string {
  const parts = ['steps_type == "DANCE_SINGLE"'];
  if (q !== undefined) parts.push(`search(${quote(q)})`);
  const levels = [min !== undefined && `s.level >= ${min}`, max !== undefined && `s.level <= ${max}`].filter(Boolean);
  if (levels.length > 0) parts.push(`steps.exists(s, ${levels.join(" && ")})`);
  return parts.join(" && ");
}

/** A text in CEL. It has the escapes of JSON. */
export function quote(text: string): string {
  return JSON.stringify(text);
}
