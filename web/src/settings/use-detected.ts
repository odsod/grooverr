import { createClient } from "@connectrpc/connect";
import { useQuery } from "@tanstack/react-query";

import { transport } from "@/api/client";
import { GameService } from "@/gen/api/grooverr/v1/game_service_pb";
import { LibraryService } from "@/gen/api/grooverr/v1/library_service_pb";
import { SongFolderService } from "@/gen/api/grooverr/v1/song_folder_service_pb";

const games = createClient(GameService, transport);
const songFolders = createClient(SongFolderService, transport);
const library = createClient(LibraryService, transport);

export type Detected = NonNullable<ReturnType<typeof useDetected>["data"]>;

/** The games and the directories with packs that Grooverr can see and that nobody added, and what is in the way. Only for an Admin. */
export function useDetected() {
  return useQuery({
    queryKey: ["detected"],
    // Somebody can connect another folder at any time.
    staleTime: 0,
    queryFn: async ({ signal }) => {
      const [ofGames, ofSongs, { dataDirectories }] = await Promise.all([
        games.detectGames({}, { signal }),
        songFolders.detectSongFolders({}, { signal }),
        library.getLibrary({ path: "library" }, { signal }),
      ]);
      return {
        games: ofGames.games,
        songFolders: ofSongs.songFolders,
        // Both look in the same place, so both say the same of it.
        problems: ofGames.problems,
        // One with a game is no place for songs, and the other way round.
        others: ofGames.otherDirectories.filter((directory) => ofSongs.otherDirectories.includes(directory)),
        dataDirectories,
      };
    },
  });
}
