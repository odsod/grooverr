import { createClient } from "@connectrpc/connect";
import { useQuery as useCall, useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { Sync } from "@/gen/api/grooverr/v1/sync_pb";
import { useLibraryState } from "@/settings/use-library-state";

/** A song is checked again some seconds after each change. */
const CHECK_MS = 2000;

/** What a person agreed to, with the songs and the pack as they were before, for an undo. */
export type Fix = {
  songs: { song: Song; offsetSeconds: number }[];
  /** The pack that will say that its songs are in sync. Not set if it stays as it is. */
  pack: Pack | undefined;
};

/** What to bring back to what its maker wrote. */
export type Original = { song: Song } | { pack: Pack };

function useClients() {
  const transport = useTransport();
  return useMemo(
    () => ({ songs: createClient(SongService, transport), packs: createClient(PackService, transport) }),
    [transport],
  );
}

/** How long to wait before the same songs are read again, or `false` if nothing will come. */
export function useCheckInterval(): (songs: Song[] | undefined) => number | false {
  const { data: library } = useLibraryState();
  return (songs) =>
    library?.syncMeasurementEnabled && songs?.some(({ syncMeasurement }) => !syncMeasurement) ? CHECK_MS : false;
}

/** The pack as it is now, and not as the library had it some minutes ago. */
export function usePack(path: string) {
  return useCall(PackService.method.getPack, { path }, { enabled: path !== "" }).data;
}

/** All songs of a pack, of each style. */
export function useSongsOfPack(pack: string) {
  const clients = useClients();
  const interval = useCheckInterval();
  return useQuery({
    queryKey: ["sync of pack", pack],
    queryFn: ({ signal }) =>
      allPages((pageToken) =>
        // A song that is also in another pack has its own files here.
        clients.songs.listSongs(
          { parent: pack, includeCopies: true, maxPageSize: LARGEST_PAGE, pageToken },
          { signal },
        ),
      ),
    refetchInterval: ({ state }) => interval(state.data),
  });
}

const offsets = (songs: { path: string; offsetSeconds: number }[]) => ({
  requests: songs.map(({ path, offsetSeconds }) => ({
    path,
    song: { offsetSeconds },
    updateMask: { paths: ["offset_seconds"] },
  })),
});

/** Writes a fix, takes it back, and restores what the makers wrote. All lists are read again after each. */
export function useSyncChanges() {
  const { songs: songClient, packs: packClient } = useClients();
  const queryClient = useQueryClient();
  const onSettled = () => queryClient.invalidateQueries();

  const fix = useMutation({
    /** Gives why the pack could not be written, if the songs are already fixed. The same call again goes on. */
    mutationFn: async ({ songs, pack }: Fix): Promise<{ packError?: unknown }> => {
      if (songs.length > 0)
        await songClient.batchUpdateSongs(
          offsets(songs.map(({ song, offsetSeconds }) => ({ path: song.path, offsetSeconds }))),
        );
      if (!pack) return {};
      try {
        await packClient.updatePack({
          path: pack.path,
          pack: { sync: Sync.NULL_SYNC },
          updateMask: { paths: ["sync"] },
        });
      } catch (packError) {
        if (songs.length === 0) throw packError;
        return { packError };
      }
      return {};
    },
    onSettled,
  });

  const undo = useMutation({
    mutationFn: async ({ songs, pack }: Fix) => {
      if (pack && !pack.corrected) {
        await packClient.restorePack({ path: pack.path });
        return;
      }
      // First the pack, so that no song is right in a pack that says another thing.
      if (pack) {
        const { sync } = pack;
        const isKnown = sync === Sync.NULL_SYNC || sync === Sync.ITG_SYNC;
        await packClient.updatePack({
          path: pack.path,
          pack: isKnown ? { sync } : {},
          updateMask: { paths: ["sync"] },
        });
      }
      const all = songs.map(({ song }) => song);
      const [changed, untouched] = [all.filter((song) => song.corrected), all.filter((song) => !song.corrected)];
      if (changed.length > 0) await songClient.batchUpdateSongs(offsets(changed));
      if (untouched.length > 0)
        await songClient.batchRestoreSongs({ requests: untouched.map(({ path }) => ({ path })) });
    },
    onSettled,
  });

  const restore = useMutation({
    mutationFn: async ({ of, force }: { of: Original; force: boolean }) => {
      if ("song" in of) await songClient.restoreSong({ path: of.song.path, force });
      else await packClient.restorePack({ path: of.pack.path, force });
    },
    onSettled,
  });
  return { fix, undo, restore };
}
