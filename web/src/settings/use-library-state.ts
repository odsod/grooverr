import { timestampMs } from "@bufbuild/protobuf/wkt";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef } from "react";

import { isFromSites, isReadAgain } from "@/api/from-sites";
import { type Library, Library_State } from "@/gen/api/grooverr/v1/library_pb";
import { LibraryService } from "@/gen/api/grooverr/v1/library_service_pb";

const LIBRARY_STATE = ["library-state"];
const PATH = "library";
/** While Grooverr reads the library, so that the number of songs moves. */
const BUSY_MS = 1000;

export function isBusy({ state }: Library): boolean {
  return state === Library_State.CREATING || state === Library_State.UPDATING;
}

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(LibraryService, transport), [transport]);
}

/** How the directory of the library is, and not what is in it. */
export function useLibraryState() {
  const client = useClient();
  return useQuery({
    queryKey: LIBRARY_STATE,
    queryFn: ({ signal }) => client.getLibrary({ path: PATH }, { signal }),
    refetchInterval: ({ state }) => (state.data && isBusy(state.data) ? BUSY_MS : false),
  });
}

/** Reads all lists again after each time that Grooverr read the library, on whatever page the user is. */
export function useLibraryWatch() {
  const queryClient = useQueryClient();
  const { data: library } = useLibraryState();
  // It can be read so fast that nobody sees it busy, so only the time counts. 0 is a library that was never read.
  const readAt = library && (library.refreshTime ? timestampMs(library.refreshTime) : 0);
  const lastReadAt = useRef(readAt);
  useEffect(() => {
    if (lastReadAt.current !== undefined && lastReadAt.current !== readAt)
      void queryClient.invalidateQueries({
        // The preview of a release stays, because a new answer would start the music again.
        predicate: (query) => query.queryKey[0] !== LIBRARY_STATE[0] && (!isFromSites(query) || isReadAgain(query)),
      });
    lastReadAt.current = readAt;
  }, [readAt, queryClient]);
}

/** Something that Grooverr does with the songs, on or off. */
export type LibraryChoice = { syncMeasurementEnabled: boolean } | { videosKept: boolean };

/** Turns something that Grooverr does with the songs on or off. */
export function useLibraryChoice() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (library: LibraryChoice) => client.updateLibrary({ path: PATH, library }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: LIBRARY_STATE }),
  });
}

/** Deletes the videos behind the songs. */
export function usePurgeVideos(onDeleted: () => void) {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => client.purgeLibraryVideos({ path: PATH }),
    onSuccess: onDeleted,
    onSettled: () => queryClient.invalidateQueries({ queryKey: LIBRARY_STATE }),
  });
}

/** Looks for new and changed songs now. */
export function useRefreshLibrary() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => client.refreshLibrary({ path: PATH }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: LIBRARY_STATE }),
  });
}
