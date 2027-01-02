import type { QueryClient } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { gameProfilesQuery, gamesQuery } from "@/settings/use-games";
import { songFoldersQuery } from "@/settings/use-song-folders";

/** Reads who the user is, and what the games and song folders are. All pages with data need it at once, to know what a person can do. */
export async function loadState(queryClient: QueryClient) {
  const [me, games, songFolders, profiles] = await Promise.all([
    queryClient.ensureQueryData(meQuery),
    queryClient.ensureQueryData(gamesQuery),
    queryClient.ensureQueryData(songFoldersQuery),
    queryClient.ensureQueryData(gameProfilesQuery),
  ]);
  return { me, games, songFolders, profiles };
}
