import { createClient } from "@connectrpc/connect";
import { useQuery, useTransport } from "@connectrpc/connect-query";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { isFromSites, isReadAgain } from "@/api/from-sites";
import { Indexer_Provides } from "@/gen/api/grooverr/v1/indexer_pb";
import { type IndexerPlayer, IndexerPlayer_State } from "@/gen/api/grooverr/v1/indexer_player_pb";
import { IndexerPlayerService } from "@/gen/api/grooverr/v1/indexer_player_service_pb";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { useSites } from "@/settings/use-sites";

/** How often the page looks while Grooverr reads the plays of somebody. */
const READING_MS = 3000;

/** The sites that are on and have players. */
export function useSitesWithPlayers() {
  const { data = [] } = useSites();
  return data.filter(({ enabled, provides }) => enabled && provides.includes(Indexer_Provides.PLAYERS));
}

/** If Grooverr reads the plays of this player now. */
export function isReading({ state }: Pick<IndexerPlayer, "state">): boolean {
  return state === IndexerPlayer_State.CREATING || state === IndexerPlayer_State.UPDATING;
}

/** One that Grooverr reads. For another one, this asks the site. */
export function useSitePlayer(path: string) {
  return useQuery(
    IndexerPlayerService.method.getIndexerPlayer,
    { path },
    { refetchInterval: ({ state: { data } }) => (data && isReading(data) ? READING_MS : false) },
  );
}

/** Those whose plays Discover shows, or with words all of a site who have that name. The second one asks the site. */
export function useSitePlayers(words: string | undefined, parent = "indexers/-", enabled = true) {
  const filter = words === undefined ? "monitored" : `search(${quote(words)})`;
  return useQuery(
    IndexerPlayerService.method.listIndexerPlayers,
    { parent, filter, maxPageSize: LARGEST_PAGE },
    {
      enabled,
      refetchInterval: ({ state: { data } }) => (data?.results.some(isReading) ? READING_MS : false),
    },
  );
}

/** Who a player here is on the sites. */
export function useLinks(player: string) {
  return useQuery(PlayerService.method.getPlayer, { path: player }, { enabled: player !== "" });
}

export function useSitePlayerChanges() {
  const transport = useTransport();
  const sitePlayers = useMemo(() => createClient(IndexerPlayerService, transport), [transport]);
  const players = useMemo(() => createClient(PlayerService, transport), [transport]);
  const queryClient = useQueryClient();
  // The plays, the numbers of the player and what Discover finds are different after it.
  // The preview stays, because a new answer would start the music again.
  const onSettled = () =>
    queryClient.invalidateQueries({ predicate: (query) => !isFromSites(query) || isReadAgain(query) });
  return {
    /** Sets all links of a player at once. */
    link: useMutation({
      mutationFn: ({ player, indexerPlayers }: { player: string; indexerPlayers: string[] }) =>
        players.updatePlayer({
          path: player,
          player: { indexerPlayers },
          // Named here and left out there, they go away.
          updateMask: { paths: ["indexer_players"] },
        }),
      onSettled,
    }),
    watch: useMutation({
      mutationFn: ({ path, monitored }: Pick<IndexerPlayer, "path" | "monitored">) =>
        sitePlayers.updateIndexerPlayer({
          path,
          indexerPlayer: { monitored },
          updateMask: { paths: ["monitored"] },
        }),
      onSettled,
    }),
    refresh: useMutation({
      mutationFn: (path: string) => sitePlayers.refreshIndexerPlayer({ path }),
      onSettled,
    }),
  };
}
