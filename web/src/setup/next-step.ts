import type { Game } from "@/gen/api/grooverr/v1/game_pb";
import type { GameProfile } from "@/gen/api/grooverr/v1/game_profile_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import type { SongFolder } from "@/gen/api/grooverr/v1/song_folder_pb";
import type { User } from "@/gen/api/grooverr/v1/user_pb";

/** What is there already. */
type State = { me: User; games: Game[]; songFolders: SongFolder[]; profiles: GameProfile[] };

/** Where this browser keeps who said that they are none of the players. */
const NOBODY = "nobody";

/**
 * The next step of the first start, or none. It comes from what is there and not from a saved progress, so a person goes on where an agent
 * stopped (ADR-0056).
 */
export function nextStep({ me, games, songFolders, profiles }: State): "find" | "who" | undefined {
  if (me.role !== Role.ADMIN) return undefined;
  if (games.length === 0 && songFolders.length === 0) return "find";
  return me.player === "" && profiles.length > 0 && localStorage.getItem(NOBODY) !== me.path ? "who" : undefined;
}

export function stayNobody(user: string) {
  localStorage.setItem(NOBODY, user);
}
