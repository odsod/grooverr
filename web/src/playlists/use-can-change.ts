import { isFieldSet } from "@bufbuild/protobuf";
import { useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import type { Course } from "@/gen/api/grooverr/v1/course_pb";
import type { Game } from "@/gen/api/grooverr/v1/game_pb";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import type { Playlist } from "@/gen/api/grooverr/v1/playlist_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { type SongFolder, SongFolderSchema } from "@/gen/api/grooverr/v1/song_folder_pb";
import { useGameProfiles, useGames } from "@/settings/use-games";
import { useSongFolders } from "@/settings/use-song-folders";

/** If this user can download, edit courses and order series, and change the lists of other players. */
export function useIsEditor(): boolean {
  const { data: me } = useSuspenseQuery(meQuery);
  return me.role === Role.EDITOR || me.role === Role.ADMIN;
}

/** If this user can delete packs and songs, and change the settings. */
export function useIsAdmin(): boolean {
  return useSuspenseQuery(meQuery).data.role === Role.ADMIN;
}

/** Until Grooverr has looked at it, nobody knows. */
const isReadOnly = (songFolder: SongFolder) =>
  isFieldSet(songFolder, SongFolderSchema.field.writable) && !songFolder.writable;

/** If there is no song folder that takes downloads, for whatever role. */
export function useTakesNoDownloads(): boolean {
  return useSongFolders().data.every(isReadOnly);
}

/** If this user can get a pack or a song. */
export function useCanGet(): boolean {
  const isEditor = useIsEditor();
  return !useTakesNoDownloads() && isEditor;
}

/** If the order of the series can be written, which is in the files of all packs. */
export function useCanOrder(): boolean {
  const isEditor = useIsEditor();
  return !useSongFolders().data.some(isReadOnly) && isEditor;
}

/** Says if the files of a pack can change. Not while it is not known which pack it is. */
export function useIsWritable(): (pack: Pack | undefined) => boolean {
  const { data } = useSongFolders();
  return (pack) => pack !== undefined && !data.some((each) => each.path === pack.songFolder && isReadOnly(each));
}

/** Says in which games a player can have another playlist. Empty is for those for everybody, and for courses. */
export function useWritableGames(): (player: string) => Game[] {
  const { data: games } = useGames();
  const { data: profiles } = useGameProfiles();
  return (player) =>
    player === ""
      ? games.filter(({ writable }) => writable)
      : games.filter(({ path }) =>
          profiles.some((each) => each.game === path && each.player === player && each.writable),
        );
}

/** Says if this user can make a playlist for a player. Empty is for everybody, which each user can. */
export function useCanMake(): (player: string) => boolean {
  const { data: me } = useSuspenseQuery(meQuery);
  const isEditor = useIsEditor();
  const gamesOf = useWritableGames();
  return (player) => (isEditor || player === "" || player === me.player) && gamesOf(player).length > 0;
}

/** Says if this user can change a playlist. */
export function useCanChange(): (playlist: Playlist) => boolean {
  const canMake = useCanMake();
  const gamesOf = useWritableGames();
  return ({ player, game }) => canMake(player) && gamesOf(player).some(({ path }) => path === game);
}

/** Says if this user can change a course, or make one if none is given. */
export function useCanChangeCourse(): (course?: Course) => boolean {
  const isEditor = useIsEditor();
  const games = useWritableGames()("");
  return (course) => isEditor && games.some(({ path }) => course === undefined || path === course.game);
}
