import { createClient } from "@connectrpc/connect";
import { useQuery, useTransport } from "@connectrpc/connect-query";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { isFromSites, isReadAgain } from "@/api/from-sites";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { Site_Provides } from "@/gen/api/grooverr/v1/site_pb";
import { type SiteProfile, SiteProfile_State } from "@/gen/api/grooverr/v1/site_profile_pb";
import { SiteProfileService } from "@/gen/api/grooverr/v1/site_profile_service_pb";
import { useSites } from "@/settings/use-sites";

/** How often the page looks while Grooverr reads the plays of somebody. */
const READING_MS = 3000;

/** The sites that are on and have players. Not set until they are known. */
export function useSitesWithPlayers() {
  const { data, error } = useSites();
  const sites = data?.filter(({ enabled, provides }) => enabled && provides.includes(Site_Provides.PROFILES));
  return { sites, error };
}

/** If Grooverr reads the plays of this player now. */
export function isReading({ state }: Pick<SiteProfile, "state">): boolean {
  return state === SiteProfile_State.INITIALIZING || state === SiteProfile_State.UPDATING;
}

/** One that Grooverr reads. For another one, this asks the site. */
export function useSiteProfile(path: string) {
  return useQuery(
    SiteProfileService.method.getSiteProfile,
    { path },
    { refetchInterval: ({ state: { data } }) => (data && isReading(data) ? READING_MS : false) },
  );
}

/** Those whose plays Discover shows, or with words all of a site who have that name. The second one asks the site. */
export function useSiteProfiles(words: string | undefined, parent = "sites/-", enabled = true) {
  const filter = words === undefined ? "monitored" : `search(${quote(words)})`;
  return useQuery(
    SiteProfileService.method.listSiteProfiles,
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

export function useSiteProfileChanges() {
  const transport = useTransport();
  const client = useMemo(() => createClient(SiteProfileService, transport), [transport]);
  const players = useMemo(() => createClient(PlayerService, transport), [transport]);
  const queryClient = useQueryClient();
  // The plays, the numbers of the player and what Discover finds are different after it.
  // The preview stays, because a new answer would start the music again.
  const onSettled = () =>
    queryClient.invalidateQueries({ predicate: (query) => !isFromSites(query) || isReadAgain(query) });
  return {
    /** Sets all links of a player at once. */
    link: useMutation({
      mutationFn: ({ player, siteProfiles }: { player: string; siteProfiles: string[] }) =>
        players.updatePlayer({
          path: player,
          player: { siteProfiles },
          // Named here and left out there, they go away.
          updateMask: { paths: ["site_profiles"] },
        }),
      onSettled,
    }),
    watch: useMutation({
      mutationFn: ({ path, monitored }: Pick<SiteProfile, "path" | "monitored">) =>
        client.updateSiteProfile({
          path,
          siteProfile: { monitored },
          updateMask: { paths: ["monitored"] },
        }),
      onSettled,
    }),
    refresh: useMutation({
      mutationFn: (path: string) => client.refreshSiteProfile({ path }),
      onSettled,
    }),
  };
}
