import { useSiteNames } from "@/discover/use-catalogue";
import type { Play } from "@/gen/api/grooverr/v1/play_pb";
import { useGames } from "@/settings/use-games";

/** The paths of the games and sites that have a play. */
export function sourcesOf({ games, sites }: Play): string[] {
  return [...games, ...sites];
}

/** What to call a game or a site. */
export function useSourceName(): (path: string) => string {
  const { data: games } = useGames();
  const siteName = useSiteNames();
  return (path) => games.find((game) => game.path === path)?.displayName ?? siteName(path);
}
