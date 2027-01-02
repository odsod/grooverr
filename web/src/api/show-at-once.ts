import type { QueryClient, QueryKey } from "@tanstack/react-query";

/**
 * Shows a change before the server has answered (ADR-0033). The next answer of the server takes it back if the call fails.
 *
 * Nothing waits here, because the next press works from what shows.
 */
export function showAtOnce<Data>(
  queryClient: QueryClient,
  queryKey: QueryKey,
  next: (old: Data | undefined) => Data | undefined,
): void {
  // Else a read that is on its way could bring back what was before.
  void queryClient.cancelQueries({ queryKey });
  queryClient.setQueryData<Data>(queryKey, next);
}
