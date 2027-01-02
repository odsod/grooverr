import { isFieldSet } from "@bufbuild/protobuf";
import { timestampMs } from "@bufbuild/protobuf/wkt";
import { createClient } from "@connectrpc/connect";
import { queryOptions, useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { transport } from "@/api/client";
import { isFromSites, isReadAgain } from "@/api/from-sites";
import { type SongFolder, SongFolder_State, SongFolderSchema } from "@/gen/api/grooverr/v1/song_folder_pb";
import { SongFolderService } from "@/gen/api/grooverr/v1/song_folder_service_pb";

const client = createClient(SongFolderService, transport);
const SONG_FOLDERS = ["song-folders"];
/** While Grooverr reads one, so that the number of songs moves. */
const BUSY_MS = 1000;

export function isBusy({ state }: SongFolder): boolean {
  return state === SongFolder_State.INITIALIZING || state === SongFolder_State.UPDATING;
}

/** If it is read for the first time, and its songs are not all there yet. */
export function isFirstRead({ state }: SongFolder): boolean {
  return state === SongFolder_State.INITIALIZING;
}

/** If nothing can be written there. Until Grooverr has looked at it, nobody knows. */
export function isReadOnly(songFolder: SongFolder): boolean {
  return isFieldSet(songFolder, SongFolderSchema.field.writable) && !songFolder.writable;
}

/** The directories with packs, in their order. All pages with data need them, so they are read before they show. */
export const songFoldersQuery = queryOptions({
  queryKey: SONG_FOLDERS,
  queryFn: ({ signal }) =>
    allPages((pageToken) => client.listSongFolders({ maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
  refetchInterval: ({ state }) => (state.data?.some(isBusy) ? BUSY_MS : false),
});

export function useSongFolders() {
  return useSuspenseQuery(songFoldersQuery);
}

/** What to call the song folder of a pack. Not set if there is only one, because then nobody needs to think of it (ADR-0055). */
export function useSongFolderName(): (path: string) => string | undefined {
  const { data } = useSongFolders();
  return (path) => (data.length > 1 ? data.find((each) => each.path === path)?.displayName : undefined);
}

/** Reads all lists again after each time that Grooverr read a song folder, on whatever page the user is. */
export function useSongFolderWatch() {
  const queryClient = useQueryClient();
  const { data: songFolders } = useSongFolders();
  // One can be read so fast that nobody sees it busy, so only the times count. 0 is one that was never read.
  const readAt = songFolders
    .map(({ path, refreshTime }) => `${path} ${String(refreshTime ? timestampMs(refreshTime) : 0)}`)
    .join();
  const lastReadAt = useRef(readAt);
  useEffect(() => {
    if (lastReadAt.current !== readAt)
      void queryClient.invalidateQueries({
        // The preview of a release stays, because a new answer would start the music again.
        predicate: (query) => query.queryKey[0] !== SONG_FOLDERS[0] && (!isFromSites(query) || isReadAgain(query)),
      });
    lastReadAt.current = readAt;
  }, [readAt, queryClient]);
}

/** The values of a song folder that a person sets. */
export type SongFolderValues = Pick<SongFolder, "directory" | "displayName">;

export function useSongFolderChanges() {
  const queryClient = useQueryClient();
  const onSettled = () => queryClient.invalidateQueries({ queryKey: SONG_FOLDERS });
  // The packs of it come or go, and with them songs on all lists.
  const onPacksSettled = () => queryClient.invalidateQueries();
  return {
    /** Looks for new and changed songs now. */
    refresh: useMutation({ mutationFn: (path: string) => client.refreshSongFolder({ path }), onSettled }),
    add: useMutation({
      mutationFn: (songFolder: Partial<SongFolderValues>) => client.createSongFolder({ songFolder }),
      onSettled: onPacksSettled,
    }),
    save: useMutation({
      mutationFn: ({
        path,
        ...songFolder
      }: { path: string } & Partial<Pick<SongFolder, keyof SongFolderValues | "position">>) =>
        client.updateSongFolder({ path, songFolder }),
      onSettled: onPacksSettled,
    }),
    remove: useMutation({ mutationFn: (path: string) => client.deleteSongFolder({ path }), onSettled: onPacksSettled }),
  };
}
