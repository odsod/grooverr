import { Select } from "@/components/select";
import type { Game } from "@/gen/api/grooverr/v1/game_pb";

/** In which game a new list is, as `game` of a form. Not there if there is nothing to choose. */
export function GameSelect({ games }: { games: Game[] }) {
  if (games.length < 2) return null;
  return (
    <label className="grid gap-1.5">
      In the game
      <Select name="game">
        {games.map(({ path, displayName }) => (
          <option key={path} value={path}>
            {displayName}
          </option>
        ))}
      </Select>
    </label>
  );
}
