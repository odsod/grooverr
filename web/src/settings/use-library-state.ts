import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { LibraryService } from "@/gen/api/grooverr/v1/library_service_pb";

const LIBRARY_STATE = ["library-state"];
const PATH = "library";

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(LibraryService, transport), [transport]);
}

/** What is true for the library as a whole, and not what is in it. */
export function useLibraryState() {
  const client = useClient();
  return useQuery({
    queryKey: LIBRARY_STATE,
    queryFn: ({ signal }) => client.getLibrary({ path: PATH }, { signal }),
  });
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
