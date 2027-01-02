import { timestampMs } from "@bufbuild/protobuf/wkt";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { isFromSites, isReadAgain } from "@/api/from-sites";
import { type SongFolder, SongFolder_State } from "@/gen/api/grooverr/v1/song_folder_pb";
import { SongFolderService } from "@/gen/api/grooverr/v1/song_folder_service_pb";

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

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(SongFolderService, transport), [transport]);
}

/** The directories with packs, in their order. */
export function useSongFolders() {
  const client = useClient();
  return useQuery({
    queryKey: SONG_FOLDERS,
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listSongFolders({ maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
    refetchInterval: ({ state }) => (state.data?.some(isBusy) ? BUSY_MS : false),
  });
}

/** Reads all lists again after each time that Grooverr read a song folder, on whatever page the user is. */
export function useSongFolderWatch() {
  const queryClient = useQueryClient();
  const { data: songFolders } = useSongFolders();
  // One can be read so fast that nobody sees it busy, so only the times count. 0 is one that was never read.
  const readAt = songFolders
    ?.map(({ path, refreshTime }) => `${path} ${String(refreshTime ? timestampMs(refreshTime) : 0)}`)
    .join();
  const lastReadAt = useRef(readAt);
  useEffect(() => {
    if (lastReadAt.current !== undefined && lastReadAt.current !== readAt)
      void queryClient.invalidateQueries({
        // The preview of a release stays, because a new answer would start the music again.
        predicate: (query) => query.queryKey[0] !== SONG_FOLDERS[0] && (!isFromSites(query) || isReadAgain(query)),
      });
    lastReadAt.current = readAt;
  }, [readAt, queryClient]);
}

/** Looks for new and changed songs now. */
export function useRefreshSongFolder() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (path: string) => client.refreshSongFolder({ path }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: SONG_FOLDERS }),
  });
}
