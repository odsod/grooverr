import { Select } from "@/components/select";
import type { Player } from "@/gen/api/grooverr/v1/player_pb";
import { useWritableGames } from "@/playlists/use-can-change";
import { NEW_PLAYER } from "@/settings/use-people";

type PlayerSelectProps = {
  id?: string;
  label?: string;
  players: Player[];
  /** A path, `NEW_PLAYER`, or empty for nobody. */
  value: string;
  disabled?: boolean;
  onChoose: (player: string) => void;
};

/** Who somebody is in the game. */
export function PlayerSelect({ id, label, players, value, disabled, onChoose }: PlayerSelectProps) {
  const canMake = useWritableGames()("").length > 0;
  return (
    <Select
      id={id}
      aria-label={label}
      className="w-full"
      value={value}
      disabled={disabled}
      onChange={({ target }) => onChoose(target.value)}
    >
      <option value="">Does not dance</option>
      {/* A new one gets a profile in a game. */}
      {canMake && <option value={NEW_PLAYER}>A new player</option>}
      {players.map(({ path, displayName }) => (
        <option key={path} value={path}>
          {displayName}
        </option>
      ))}
    </Select>
  );
}
