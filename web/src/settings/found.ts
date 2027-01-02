import { counted } from "@/components/counted";
import type { Game } from "@/gen/api/grooverr/v1/game_pb";
import type { Problem } from "@/gen/api/grooverr/v1/problem_pb";
import type { SongFolder } from "@/gen/api/grooverr/v1/song_folder_pb";
import { canWrite, GAME_TYPES } from "@/settings/use-games";
import { isReadOnly } from "@/settings/use-song-folders";

/** A game or a song folder that somebody can add. */
export type Found = {
  name: string;
  /** What it is, and how much is in it. */
  about: string;
  directory: string;
  /** The way it is mounted or the kind of game, and nothing that is wrong. */
  isReadOnly: boolean;
  problems: Problem[];
};

export function foundGame({ type, displayName, directory, profileCount, writable, problems }: Game): Found {
  return {
    name: displayName,
    about: [GAME_TYPES[type], counted(profileCount, "player")].join(" · "),
    directory,
    isReadOnly: canWrite(type) && !writable && problems.length === 0,
    problems,
  };
}

export function foundSongFolder(songFolder: SongFolder): Found {
  const { displayName, directory, packCount, problems } = songFolder;
  return {
    name: displayName,
    about: ["Songs", counted(packCount, "pack")].join(" · "),
    directory,
    isReadOnly: isReadOnly(songFolder) && problems.length === 0,
    problems,
  };
}
