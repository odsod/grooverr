import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";

/** Something that has files of its own. */
export type InLibrary = { pack: Pack } | { song: Song };

const ON_A_LIST = 'in_playlist("playlists/-") || in_course("courses/-")';

/** The songs of a pack that are on a playlist or in a course, or the one song if it is. */
export function useListed(of: InLibrary) {
  const transport = useTransport();
  const client = useMemo(() => createClient(SongService, transport), [transport]);
  const parent = "pack" in of ? of.pack.path : of.song.pack;
  return useQuery({
    queryKey: ["songs on lists", parent],
    queryFn: ({ signal }) =>
      allPages((pageToken) =>
        client.listSongs(
          { parent, filter: ON_A_LIST, includeCopies: true, maxPageSize: LARGEST_PAGE, pageToken },
          { signal },
        ),
      ),
    select: (songs) => ("pack" in of ? songs : songs.filter(({ path }) => path === of.song.path)),
  });
}

/** Deletes the files of a pack or a song. Almost each list can have it, so all of them are read again. */
export function useDelete(onDeleted: () => void) {
  const transport = useTransport();
  const clients = useMemo(
    () => ({ packs: createClient(PackService, transport), songs: createClient(SongService, transport) }),
    [transport],
  );
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (of: InLibrary) =>
      "pack" in of
        ? clients.packs.deletePack({ path: of.pack.path, force: true })
        : clients.songs.deleteSong({ path: of.song.path }),
    onSuccess: () => {
      // First, because nobody can read its details any more.
      onDeleted();
      void queryClient.invalidateQueries();
    },
  });
}
