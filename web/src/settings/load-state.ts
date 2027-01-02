import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";

import { isSignedOut, meQuery } from "@/api/client";
import { gameProfilesQuery, gamesQuery } from "@/settings/use-games";
import { songFoldersQuery } from "@/settings/use-song-folders";

/**
 * Reads who the user is, and what the games and song folders are. All pages with data need it at once, to know what a person can do. Who has no login
 * goes there, and then comes back to `next`.
 */
export async function loadState(queryClient: QueryClient, next: string) {
  try {
    const [me, games, songFolders, profiles] = await Promise.all([
      queryClient.ensureQueryData(meQuery),
      queryClient.ensureQueryData(gamesQuery),
      queryClient.ensureQueryData(songFoldersQuery),
      queryClient.ensureQueryData(gameProfilesQuery),
    ]);
    return { me, games, songFolders, profiles };
  } catch (error) {
    if (isSignedOut(error)) throw redirect({ to: "/login", search: { next } });
    throw error;
  }
}
