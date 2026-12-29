import { timestampMs } from "@bufbuild/protobuf/wkt";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef } from "react";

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
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: LIBRARY_STATE,
    queryFn: ({ signal }) => client.getLibrary({ path: PATH }, { signal }),
    refetchInterval: ({ state }) => (state.data && isBusy(state.data) ? BUSY_MS : false),
  });
  // After each time that it was read, all lists of songs can be different. It can be read so fast that nobody sees it busy.
  const readAt = query.data?.refreshTime && timestampMs(query.data.refreshTime);
  const lastReadAt = useRef(readAt);
  useEffect(() => {
    if (lastReadAt.current !== undefined && lastReadAt.current !== readAt)
      void queryClient.invalidateQueries({ predicate: ({ queryKey }) => queryKey[0] !== LIBRARY_STATE[0] });
    lastReadAt.current = readAt;
  }, [readAt, queryClient]);
  return query;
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
