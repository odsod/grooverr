import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { meQuery } from "@/api/client";
import { quote } from "@/charts/search";
import { FavoriteService } from "@/gen/api/grooverr/v1/favorite_service_pb";

const KEY = ["hearts of me"];
/** The hearts also change in the game, and the server reads its files every 30 s. */
const ASK_AGAIN_MS = 30_000;

/** The hearts of the player of this user, and how to change one. A user without a player has none. */
export function useHearts() {
  const transport = useTransport();
  const client = useMemo(() => createClient(FavoriteService, transport), [transport]);
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);

  const hearts = useQuery({
    queryKey: KEY,
    // `players/me` is an error for a user without a player.
    enabled: me.player !== "",
    refetchInterval: ASK_AGAIN_MS,
    queryFn: async ({ signal }) => {
      const charts = new Set<string>();
      let pageToken = "";
      do {
        const request = { parent: "players/me", filter: `type == ${quote("CHART")}`, maxPageSize: 1000, pageToken };
        const page = await client.listFavorites(request, { signal });
        for (const { target } of page.results) if (target.case === "chart") charts.add(target.value);
        pageToken = page.nextPageToken;
      } while (pageToken !== "");
      return charts;
    },
  });

  const change = useMutation({
    // One after the other, so that two quick presses end as the last one says.
    scope: { id: "hearts" },
    mutationFn: async ({ chart, on }: { chart: string; on: boolean }) => {
      if (on)
        await client.createFavorite({ parent: "players/me", favorite: { target: { case: "chart", value: chart } } });
      else await client.deleteFavorite({ path: `players/me/favorites/chart-${chart.slice("charts/".length)}` });
    },
    // The heart shows at once. If the call fails, the next answer of the server takes it back.
    onMutate: async ({ chart, on }) => {
      await queryClient.cancelQueries({ queryKey: KEY });
      queryClient.setQueryData<Set<string>>(KEY, (old) => {
        const next = new Set(old);
        if (on) next.add(chart);
        else next.delete(chart);
        return next;
      });
    },
    onSettled: () => {
      if (queryClient.isMutating() === 1) return queryClient.invalidateQueries({ queryKey: KEY });
      return undefined;
    },
  });

  return { hearts: hearts.data, error: change.error ?? hearts.error, change: change.mutate };
}
