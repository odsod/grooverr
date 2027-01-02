import { useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { Role } from "@/gen/api/grooverr/v1/role_pb";

/** If this user can download, edit courses and order series, and change the lists of other players. */
export function useIsEditor(): boolean {
  const { data: me } = useSuspenseQuery(meQuery);
  return me.role === Role.EDITOR || me.role === Role.ADMIN;
}

/** If this user can delete packs and songs. */
export function useIsAdmin(): boolean {
  return useSuspenseQuery(meQuery).data.role === Role.ADMIN;
}

/** Says if this user can change the playlists of a player. Empty is for those for everybody, which each user can change. */
export function useCanChange(): (player: string) => boolean {
  const { data: me } = useSuspenseQuery(meQuery);
  const isEditor = useIsEditor();
  return (player) => isEditor || player === "" || player === me.player;
}
