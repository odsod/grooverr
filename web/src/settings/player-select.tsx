import { Select } from "@/components/select";
import type { Player } from "@/gen/api/grooverr/v1/player_pb";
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
      <option value={NEW_PLAYER}>A new player</option>
      {players.map(({ path, displayName }) => (
        <option key={path} value={path}>
          {displayName}
        </option>
      ))}
    </Select>
  );
}
