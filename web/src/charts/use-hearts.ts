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
/** What one call takes. */
const AT_ONCE = 1000;

/** The name of a favorite is made from what it is on, so nobody must search for it. */
function favoriteOf(path: string) {
  const id = path.slice(path.indexOf("/") + 1);
  return path.startsWith("packs/")
    ? { id: `pack-${id}`, target: { case: "pack" as const, value: path } }
    : { id: `chart-${id}`, target: { case: "chart" as const, value: path } };
}

/** The paths of the charts and packs with a heart of the player of this user, and how to change one or many. A user without a player has none. */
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
    mutationFn: async ({ paths, on }: { paths: string[]; on: boolean }) => {
      const parent = "players/me";
      for (let from = 0; from < paths.length; from += AT_ONCE) {
        const some = paths.slice(from, from + AT_ONCE).map(favoriteOf);
        // One after the other, as all changes of hearts.
        await (on
          ? client.batchCreateFavorites({
              parent,
              requests: some.map(({ target }) => ({ parent, favorite: { target } })),
            })
          : client.batchDeleteFavorites({ parent, paths: some.map(({ id }) => `${parent}/favorites/${id}`) }));
      }
    },
    // The hearts show at once. If the call fails, the next answer of the server takes it back.
    onMutate: ({ paths, on }) =>
      showAtOnce<Set<string>>(queryClient, KEY, (old) => {
        const next = new Set(old);
        for (const path of paths) {
          if (on) next.add(path);
          else next.delete(path);
        }
        return next;
      }),
    onError: (failure, { paths }) => onFailed(paths.join(" "), failure),
    onSuccess: (_, { paths }) => onWorked(paths.join(" ")),
    // Nothing waits for these reads, or a slow one would hold back the next change.
    onSettled: () => {
      if (queryClient.isMutating() === 1) void queryClient.invalidateQueries({ queryKey: HEARTS });
    },
  });

  return { hearts: hearts.data, isLoading: hearts.isLoading, error: error ?? hearts.error, change: change.mutate };
}
