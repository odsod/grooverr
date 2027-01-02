import { cn } from "cn";

import { counted } from "@/components/counted";
import { Problems } from "@/components/problems";
import { Select } from "@/components/select";
import type { GameProfile } from "@/gen/api/grooverr/v1/game_profile_pb";
import type { Player } from "@/gen/api/grooverr/v1/player_pb";
import { BOX } from "@/settings/section";

type ProfileListProps = {
  profiles: GameProfile[];
  players: Player[];
  gameName: (path: string) => string | undefined;
  disabled: boolean;
  /** A player, or empty for one of its own. */
  onChoose: (profile: string, player: string) => void;
};

/** Who each profile of the games is. To give two the same player joins them, and to give one a player of its own separates them. */
export function ProfileList({ profiles, players, gameName, disabled, onChoose }: ProfileListProps) {
  // Two players to join often have the same name, so the games say which one is which.
  const names = players.map(({ path, displayName }) => {
    const games = profiles.filter(({ player }) => player === path).map(({ game }) => gameName(game));
    return { path, name: [displayName, games.join(", ")].filter(Boolean).join(" · ") };
  });
  // Those of one person are together.
  const sorted = profiles.toSorted((a, b) => players.findIndex(isOf(a)) - players.findIndex(isOf(b)));
  return (
    <ul aria-label="Players in the games" className={cn(BOX, "divide-y")}>
      {sorted.map(({ path, displayName, game, initials, playCount, player, problems }) => {
        const isJoined = profiles.some((each) => each.path !== path && each.player === player);
        const name = `${displayName} in ${gameName(game) ?? "the game"}`;
        return (
          <li key={path} className="grid gap-2 p-3">
            <div className="flex flex-wrap items-center gap-2">
              <div className="min-w-40 flex-1">
                <p className="font-medium wrap-anywhere">{name}</p>
                <p className="text-muted-foreground tabular-nums">
                  {[initials, counted(playCount, "play")].filter(Boolean).join(" · ")}
                </p>
              </div>
              <Select
                aria-label={`Who is ${name}`}
                className="sm:w-60"
                value={player}
                disabled={disabled}
                onChange={({ target }) => onChoose(path, target.value)}
              >
                {isJoined && <option value="">Somebody else</option>}
                {names.map((each) => (
                  <option key={each.path} value={each.path}>
                    {each.name}
                  </option>
                ))}
              </Select>
            </div>
            <Problems problems={problems} />
          </li>
        );
      })}
    </ul>
  );
}

const isOf =
  ({ player }: GameProfile) =>
  ({ path }: Player) =>
    path === player;
