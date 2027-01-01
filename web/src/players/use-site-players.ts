import { createClient } from "@connectrpc/connect";
import { useQuery, useTransport } from "@connectrpc/connect-query";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { isFromSites, isReadAgain } from "@/api/from-sites";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { Site_Provides } from "@/gen/api/grooverr/v1/site_pb";
import { type SitePlayer, SitePlayer_State } from "@/gen/api/grooverr/v1/site_player_pb";
import { SitePlayerService } from "@/gen/api/grooverr/v1/site_player_service_pb";
import { useSites } from "@/settings/use-sites";

/** How often the page looks while Grooverr reads the plays of somebody. */
const READING_MS = 3000;

/** The sites that are on and have players. Not set until they are known. */
export function useSitesWithPlayers() {
  const { data, error } = useSites();
  const sites = data?.filter(({ enabled, provides }) => enabled && provides.includes(Site_Provides.PLAYERS));
  return { sites, error };
}

/** If Grooverr reads the plays of this player now. */
export function isReading({ state }: Pick<SitePlayer, "state">): boolean {
  return state === SitePlayer_State.CREATING || state === SitePlayer_State.UPDATING;
}

/** One that Grooverr reads. For another one, this asks the site. */
export function useSitePlayer(path: string) {
  return useQuery(
    SitePlayerService.method.getSitePlayer,
    { path },
    { refetchInterval: ({ state: { data } }) => (data && isReading(data) ? READING_MS : false) },
  );
}

/** Those whose plays Discover shows, or with words all of a site who have that name. The second one asks the site. */
export function useSitePlayers(words: string | undefined, parent = "sites/-", enabled = true) {
  const filter = words === undefined ? "monitored" : `search(${quote(words)})`;
  return useQuery(
    SitePlayerService.method.listSitePlayers,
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
  const client = useMemo(() => createClient(SitePlayerService, transport), [transport]);
  const players = useMemo(() => createClient(PlayerService, transport), [transport]);
  const queryClient = useQueryClient();
  // The plays, the numbers of the player and what Discover finds are different after it.
  // The preview stays, because a new answer would start the music again.
  const onSettled = () =>
    queryClient.invalidateQueries({ predicate: (query) => !isFromSites(query) || isReadAgain(query) });
  return {
    /** Sets all links of a player at once. */
    link: useMutation({
      mutationFn: ({ player, sitePlayers }: { player: string; sitePlayers: string[] }) =>
        players.updatePlayer({
          path: player,
          player: { sitePlayers },
          // Named here and left out there, they go away.
          updateMask: { paths: ["site_players"] },
        }),
      onSettled,
    }),
    watch: useMutation({
      mutationFn: ({ path, monitored }: Pick<SitePlayer, "path" | "monitored">) =>
        client.updateSitePlayer({
          path,
          sitePlayer: { monitored },
          updateMask: { paths: ["monitored"] },
        }),
      onSettled,
    }),
    refresh: useMutation({
      mutationFn: (path: string) => client.refreshSitePlayer({ path }),
      onSettled,
    }),
  };
}
