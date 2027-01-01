import { useQuery } from "@connectrpc/connect-query";
import { useSuspenseQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { UserIcon } from "lucide-react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { meQuery } from "@/api/client";
import { QuietChoice } from "@/components/quiet-choice";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { useIsEditor } from "@/playlists/use-can-change";

/** The path of the player whose picks show: the one in the address, or else your own. Empty if you have none. */
export function useChosenPlayer(): string {
  const { data: me } = useSuspenseQuery(meQuery);
  const { player } = useSearch({ from: "/_app" });
  return player ?? me.player;
}

/** The name of a player who is not you. Not set if they are, or while it is not known. */
export function useOtherPlayer(player: string): string | undefined {
  const { data: me } = useSuspenseQuery(meQuery);
  const isOther = player !== "" && player !== me.player;
  const { data } = useQuery(PlayerService.method.listPlayers, { maxPageSize: LARGEST_PAGE }, { enabled: isOther });
  return isOther ? data?.results.find(({ path }) => path === player)?.displayName : undefined;
}

/**
 * Shows what is yours, or what is of another player. It is there for those who can change the lists of others. A Member
 * sees it only without a player, or after a link to what another has, as the way back.
 */
export function PlayerMenu() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data } = useQuery(PlayerService.method.listPlayers, { maxPageSize: LARGEST_PAGE });
  const { player } = useSearch({ from: "/_app" });
  const navigate = useNavigate();
  // Who can change the lists of everybody can change those of others.
  const canChangeOthers = useIsEditor();
  if (!data || (!canChangeOthers && player === undefined && me.player !== "")) return null;
  const own = data.results.find(({ path }) => path === me.player);
  return (
    <QuietChoice
      icon={<UserIcon />}
      all={own?.displayName ?? "Choose a player"}
      options={data.results
        .filter((each) => each !== own)
        .map(({ path, displayName }) => ({ value: path, name: displayName }))}
      value={player}
      // What is open stays behind, because the other list may not have it.
      onChange={(next) => void navigate({ to: ".", search: { player: next } })}
    />
  );
}
