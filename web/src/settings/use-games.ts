import { createClient } from "@connectrpc/connect";
import { queryOptions, useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { transport } from "@/api/client";
import { type Game, Game_Type } from "@/gen/api/grooverr/v1/game_pb";
import { GameProfileService } from "@/gen/api/grooverr/v1/game_profile_service_pb";
import { GameService } from "@/gen/api/grooverr/v1/game_service_pb";

const client = createClient(GameService, transport);
const profiles = createClient(GameProfileService, transport);

export const GAME_TYPES: Record<Game_Type, string> = {
  [Game_Type.TYPE_UNSPECIFIED]: "A game",
  [Game_Type.DEADSYNC]: "DeadSync",
  [Game_Type.ITGMANIA]: "ITGmania",
  [Game_Type.STEPMANIA]: "StepMania 5",
  [Game_Type.PROJECT_OUTFOX]: "Project OutFox",
};

/** If Grooverr writes into games of this type at all. */
export function canWrite(type: Game_Type): boolean {
  return type === Game_Type.DEADSYNC;
}

/** The games, in their order. All pages with data need them, so they are read before they show. */
export const gamesQuery = queryOptions({
  queryKey: ["games"],
  queryFn: ({ signal }) =>
    allPages((pageToken) => client.listGames({ maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
});

/** What each person has in each game. */
export const gameProfilesQuery = queryOptions({
  queryKey: ["game-profiles"],
  queryFn: ({ signal }) =>
    allPages((pageToken) =>
      profiles.listGameProfiles({ parent: "games/-", maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
    ),
});

export function useGames() {
  return useSuspenseQuery(gamesQuery);
}

export function useGameProfiles() {
  return useSuspenseQuery(gameProfilesQuery);
}

/** What to call the game of a list. Not set if there is only one, because then nobody needs to think of it (ADR-0056). */
export function useGameName(): (path: string) => string | undefined {
  const { data } = useGames();
  return (path) => (data.length > 1 ? data.find((each) => each.path === path)?.displayName : undefined);
}

/** The values of a game that a person sets. */
export type GameValues = Pick<
  Game,
  "directory" | "displayName" | "gameCoursesDirectories" | "playsEnabled" | "position" | "timeZone"
>;
export type NewGame = Pick<Game, "type" | "directory"> & Partial<Pick<Game, "displayName">>;
type GameChange = { path: string; game: Partial<GameValues>; updateMask?: { paths: string[] } };

export function useGameChanges() {
  const queryClient = useQueryClient();
  // Its players, lists and plays come or go, which are in all places.
  const onSettled = () => queryClient.invalidateQueries();
  return {
    add: useMutation({ mutationFn: (game: NewGame) => client.createGame({ game }), onSettled }),
    save: useMutation({ mutationFn: (change: GameChange) => client.updateGame(change), onSettled }),
    // With its players, as the question before it says.
    remove: useMutation({ mutationFn: (path: string) => client.deleteGame({ path, force: true }), onSettled }),
    /** Says whose a profile is. Without a player, it gets one of its own. */
    setPlayer: useMutation({
      mutationFn: ({ path, player }: { path: string; player: string }) =>
        profiles.updateGameProfile({
          path,
          gameProfile: player === "" ? {} : { player },
          updateMask: { paths: ["player"] },
        }),
      onSettled,
    }),
  };
}
