import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import type { Role } from "@/gen/api/grooverr/v1/role_pb";
import type { User } from "@/gen/api/grooverr/v1/user_pb";
import { UserService } from "@/gen/api/grooverr/v1/user_service_pb";

const PEOPLE = ["people"];

/** For the choice of a player: make one with the name of the user. */
export const NEW_PLAYER = "new";

export type NewPerson = {
  id: string;
  displayName: string;
  /** Empty for an agent, which works only with keys. */
  password: string;
  role: Role;
  /** A path, `NEW_PLAYER`, or empty for who does not dance. */
  player: string;
};

/** All who use Grooverr, and the players that they can be. */
export function usePeople() {
  const transport = useTransport();
  const users = useMemo(() => createClient(UserService, transport), [transport]);
  const players = useMemo(() => createClient(PlayerService, transport), [transport]);
  return useQuery({
    queryKey: PEOPLE,
    queryFn: async ({ signal }) => {
      const all = { maxPageSize: LARGEST_PAGE };
      const [allUsers, allPlayers] = await Promise.all([
        allPages((pageToken) => users.listUsers({ ...all, pageToken }, { signal })),
        allPages((pageToken) => players.listPlayers({ ...all, pageToken }, { signal })),
      ]);
      return { users: allUsers, players: allPlayers };
    },
  });
}

/** How to call a user. Somebody who is deleted since has only the name to log in with, or none. */
export function useUserNames(): (user: string) => string {
  const { data } = usePeople();
  return (user) =>
    data?.users.find(({ path }) => path === user)?.displayName ?? (user.replace("users/", "") || "Somebody");
}

export function usePeopleChanges() {
  const transport = useTransport();
  const users = useMemo(() => createClient(UserService, transport), [transport]);
  const players = useMemo(() => createClient(PlayerService, transport), [transport]);
  const queryClient = useQueryClient();
  // A new player shows in other places too, and an Admin can change their own.
  const onSettled = () => queryClient.invalidateQueries();
  const realPlayer = async (player: string, displayName: string) =>
    player === NEW_PLAYER ? (await players.createPlayer({ player: { displayName } })).path : player;
  return {
    add: useMutation({
      mutationFn: async ({ id, displayName, password, role, player }: NewPerson) => {
        const user = await users.createUser({
          id,
          user: { ...(displayName && { displayName }), ...(password && { password }) },
        });
        // The person is there now, also if the rest fails. To add them again would only say that the name is taken.
        try {
          const path = await realPlayer(player, user.displayName);
          await users.updateUserAccess({
            path: `${user.path}/access`,
            userAccess: { role, ...(path && { player: path }) },
          });
          return { user, accessError: undefined };
        } catch (accessError) {
          return { user, accessError };
        }
      },
      onSettled,
    }),
    setRole: useMutation({
      mutationFn: ({ path, role }: { path: string; role: Role }) =>
        users.updateUserAccess({ path: `${path}/access`, userAccess: { role } }),
      onSettled,
    }),
    setPlayer: useMutation({
      mutationFn: async ({ user, player }: { user: User; player: string }) => {
        const path = await realPlayer(player, user.displayName);
        await users.updateUserAccess({
          path: `${user.path}/access`,
          userAccess: path ? { player: path } : {},
          // Named here and left out there, it goes away.
          updateMask: { paths: ["player"] },
        });
      },
      onSettled,
    }),
    setPassword: useMutation({
      mutationFn: ({ path, password }: { path: string; password: string }) =>
        users.updateUser({ path, user: { password } }),
    }),
    remove: useMutation({
      // With their logins and keys, as the question before it says.
      mutationFn: (path: string) => users.deleteUser({ path, force: true }),
      onSettled,
    }),
  };
}
