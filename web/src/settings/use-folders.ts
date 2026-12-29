import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { type Folder, Folder_State } from "@/gen/api/grooverr/v1/folder_pb";
import { FolderService } from "@/gen/api/grooverr/v1/folder_service_pb";

const FOLDERS = ["folders"];
/** While Grooverr reads a folder, so that the number of songs moves. */
const BUSY_MS = 1000;

export function isBusy({ state }: Folder): boolean {
  return state === Folder_State.CREATING || state === Folder_State.UPDATING;
}

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(FolderService, transport), [transport]);
}

/** The folders of the library, the first added first. */
export function useFolders() {
  const client = useClient();
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: FOLDERS,
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listFolders({ maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
    refetchInterval: ({ state }) => (state.data?.some(isBusy) ? BUSY_MS : false),
  });
  // When a folder is read, all lists of songs can be different.
  const busy = query.data?.some(isBusy) ?? false;
  const wasBusy = useRef(false);
  useEffect(() => {
    if (wasBusy.current && !busy)
      void queryClient.invalidateQueries({ predicate: ({ queryKey }) => queryKey[0] !== FOLDERS[0] });
    wasBusy.current = busy;
  }, [busy, queryClient]);
  return query;
}

/** Adds a folder, looks for changes in one, or takes one out of the library. */
export function useFolderChanges() {
  const client = useClient();
  const queryClient = useQueryClient();
  const onSettled = () => queryClient.invalidateQueries({ queryKey: FOLDERS });
  return {
    add: useMutation({
      mutationFn: (directory: string) => client.createFolder({ folder: { directory } }),
      onSettled,
    }),
    refresh: useMutation({ mutationFn: (path: string) => client.refreshFolder({ path }), onSettled }),
    remove: useMutation({
      mutationFn: ({ path }: Folder) => client.deleteFolder({ path }),
      // Its songs are gone from all lists at once.
      onSettled: () => queryClient.invalidateQueries(),
    }),
  };
}
