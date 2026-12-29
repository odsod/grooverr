/** The address of a list of songs: which chart is open. */
export type OpenSearch = { chart?: string | undefined };

export function readOpenSearch({ chart }: Record<string, unknown>): OpenSearch {
  return typeof chart === "string" ? { chart } : {};
}
