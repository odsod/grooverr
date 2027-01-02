import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { meQuery } from "@/api/client";
import { showAtOnce } from "@/api/show-at-once";
import { useKeptError } from "@/api/use-kept-error";
import { FavoriteService } from "@/gen/api/grooverr/v1/favorite_service_pb";

/** All that is about hearts starts with this, so that a change asks for all of it again. */
const HEARTS = ["hearts"];
const KEY = [...HEARTS, "of me"];
/** The hearts also change in the game, and the server reads its files every 30 s. */
const ASK_AGAIN_MS = 30_000;

/** The name of a favorite is made from what it is on, so nobody must search for it. */
function favoriteOf(path: string) {
  const id = path.slice(path.indexOf("/") + 1);
  return path.startsWith("packs/")
    ? { id: `pack-${id}`, target: { case: "pack" as const, value: path } }
    : { id: `chart-${id}`, target: { case: "chart" as const, value: path } };
}

/** The paths of the charts and packs with a heart of the player of this user, and how to change one. A user without a player has none. */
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
      const request = { parent: "players/me", filter: 'type in ["CHART", "PACK"]', maxPageSize: LARGEST_PAGE };
      const favorites = await allPages((pageToken) => client.listFavorites({ ...request, pageToken }, { signal }));
      return new Set(
        favorites.flatMap(({ target }) => (target.case === "chart" || target.case === "pack" ? [target.value] : [])),
      );
    },
  });

  const { error, onFailed, onWorked } = useKeptError();
  const change = useMutation({
    // One after the other, so that two quick presses end as the last one says.
    scope: { id: "hearts" },
    mutationFn: async ({ path, on }: { path: string; on: boolean }) => {
      const { id, target } = favoriteOf(path);
      if (on) await client.createFavorite({ parent: "players/me", favorite: { target } });
      else await client.deleteFavorite({ path: `players/me/favorites/${id}` });
    },
    // The heart shows at once. If the call fails, the next answer of the server takes it back.
    onMutate: ({ path, on }) =>
      showAtOnce<Set<string>>(queryClient, KEY, (old) => {
        const next = new Set(old);
        if (on) next.add(path);
        else next.delete(path);
        return next;
      }),
    onError: (failure, { path }) => onFailed(path, failure),
    onSuccess: (_, { path }) => onWorked(path),
    // Nothing waits for these reads, or a slow one would hold back the next change.
    onSettled: () => {
      if (queryClient.isMutating() === 1) void queryClient.invalidateQueries({ queryKey: HEARTS });
    },
  });

  return { hearts: hearts.data, isLoading: hearts.isLoading, error: error ?? hearts.error, change: change.mutate };
}
