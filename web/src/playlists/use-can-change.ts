import { useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { Role } from "@/gen/api/grooverr/v1/role_pb";

/** Says if this user can change the lists of a player. Empty is for the lists of everybody. */
export function useCanChange(): (player: string) => boolean {
  const { data: me } = useSuspenseQuery(meQuery);
  const isEditor = me.role === Role.EDITOR || me.role === Role.ADMIN;
  return (player) => isEditor || (player !== "" && player === me.player);
}
