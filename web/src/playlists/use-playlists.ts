import type { MessageInitShape } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { change } from "@/api/message";
import { useKeptError } from "@/api/use-kept-error";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { type Playlist, type Playlist_Section, PlaylistSchema } from "@/gen/api/grooverr/v1/playlist_pb";
import { PlaylistService } from "@/gen/api/grooverr/v1/playlist_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { usePlayStyle } from "@/songs/play-style";
import { useSongs } from "@/songs/use-songs";

/** All that is about playlists starts with this, so that a change asks for all of it again. */
const PLAYLISTS = ["playlists"];

/** The playlists that a player sees in the game: their own, and those for everybody. */
export function usePlaylists(player: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  return useQuery({
    queryKey: [...PLAYLISTS, "of", player],
    queryFn: async ({ signal }) => {
      const filter = player === "" ? "player == null" : `player == ${quote(player)} || player == null`;
      const all = await allPages((pageToken) =>
        client.listPlaylists({ filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
      );
      return { own: all.filter((each) => each.player !== ""), shared: all.filter((each) => each.player === "") };
    },
  });
}

/** A playlist with its headings and lines. */
export function usePlaylist(path: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  return useQuery({
    queryKey: [...PLAYLISTS, "one", path],
    queryFn: ({ signal }) => client.getPlaylist({ path }, { signal }),
  });
}

export function useCreatePlaylist() {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (playlist: MessageInitShape<typeof PlaylistSchema>) => client.createPlaylist({ playlist }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PLAYLISTS }),
  });
}

/** Puts songs at the end of a playlist. Those that are on it already stay where they are. */
export function useAddSongs() {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ path, songs }: { path: string; songs: string[] }) =>
      client.batchAddPlaylistSongs({ path, requests: songs.map((song) => ({ path, song })) }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PLAYLISTS }),
  });
}

/** Gives a playlist another name, and so another path. */
export function useRenamePlaylist() {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (request: { path: string; displayName: string }) => client.renamePlaylist(request),
    // Not that of the old path, which nobody can read any more.
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PLAYLISTS, refetchType: "none" }),
  });
}

export function useDeletePlaylist() {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (request: { path: string }) => client.deletePlaylist(request),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PLAYLISTS, refetchType: "none" }),
  });
}

/** Writes all lines of a playlist, such as in a new order. It shows at once. If it fails, the list of the server comes back. */
export function useWritePlaylist(path: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  const queryClient = useQueryClient();
  const key = [...PLAYLISTS, "one", path];
  return useMutation({
    mutationKey: key,
    // One after the other, because each needs the `etag` of the one before.
    scope: { id: path },
    mutationFn: (sections: Playlist_Section[]) => {
      const etag = queryClient.getQueryData<Playlist>(key)?.etag ?? "";
      return client.updatePlaylist({ path, playlist: { etag, sections } });
    },
    onMutate: async (sections) => {
      await queryClient.cancelQueries({ queryKey: key });
      const songCount = sections.reduce((sum, { entries }) => sum + entries.length, 0);
      queryClient.setQueryData<Playlist>(key, (old) => old && change(PlaylistSchema, old, { sections, songCount }));
    },
    // Only the `etag`, because a newer change can show already.
    onSuccess: ({ etag }) =>
      queryClient.setQueryData<Playlist>(key, (old) => old && change(PlaylistSchema, old, { etag })),
    // Nothing waits for these reads, or a slow one would hold back the next change.
    onSettled: () => {
      if (queryClient.isMutating({ mutationKey: key }) === 1)
        void queryClient.invalidateQueries({ queryKey: PLAYLISTS });
    },
  });
}

/** The paths of the playlists that have a song or a copy of it, and how to put it on one or take it off. */
export function usePlaylistsWith({ path: song, copySongs }: Song) {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  const queryClient = useQueryClient();
  const key = [...PLAYLISTS, "with", song];
  const query = useQuery({
    queryKey: key,
    queryFn: async ({ signal }) => {
      const filter = `has_song(${quote(song)})`;
      const all = await allPages((pageToken) =>
        client.listPlaylists({ filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
      );
      return new Set(all.map(({ path }) => path));
    },
  });
  const { error, onFailed, onWorked } = useKeptError();
  const mark = useMutation({
    mutationKey: PLAYLISTS,
    // One after the other, so that two quick presses end as the last one says.
    scope: { id: "playlists" },
    mutationFn: ({ playlist, on }: { playlist: string; on: boolean }) =>
      on
        ? client.addPlaylistSong({ path: playlist, song })
        : // The line can name a copy.
          client.batchRemovePlaylistSongs({
            path: playlist,
            requests: [song, ...copySongs].map((each) => ({ path: playlist, song: each })),
          }),
    // The mark shows at once. If the call fails, the next answer of the server takes it back.
    onMutate: async ({ playlist, on }) => {
      await queryClient.cancelQueries({ queryKey: key });
      queryClient.setQueryData<Set<string>>(key, (old) => {
        const next = new Set(old);
        if (on) next.add(playlist);
        else next.delete(playlist);
        return next;
      });
    },
    onError: (failure, { playlist }) => onFailed(playlist, failure),
    onSuccess: (_, { playlist }) => onWorked(playlist),
    // Nothing waits for these reads, or a slow one would hold back the next change.
    onSettled: () => {
      if (queryClient.isMutating({ mutationKey: PLAYLISTS }) === 1)
        void queryClient.invalidateQueries({ queryKey: PLAYLISTS });
    },
  });
  return { paths: query.data, error: error ?? query.error, change: mark.mutate };
}

/** The songs of a playlist. A line can name a copy of a song, so the copies are here too. */
export function usePlaylistSongs(playlist: string) {
  const { style, stepsType } = usePlayStyle();
  const filter = `in_playlist(${quote(playlist)})`;
  return useSongs({
    key: [...PLAYLISTS, "songs", playlist, style],
    songs: { parent: "packs/-", filter, includeCopies: true },
    charts: `steps_type == ${quote(StepsType[stepsType])} && ${filter}`,
  });
}

/** The songs on which a player has a heart in the chosen style, each only with the charts that have one. */
export function useHeartSongs(player: string) {
  const { style, stepsType } = usePlayStyle();
  const filter = `favorited_by(${quote(player)})`;
  const { data, error } = useSongs({
    key: ["hearts", player, "songs", style],
    songs: { parent: "packs/-", filter },
    charts: `steps_type == ${quote(StepsType[stepsType])} && ${filter}`,
  });
  // The heart of a song can be on a chart of the other style.
  return { data: data?.filter(({ charts }) => charts.length > 0), error };
}

/** How many charts have a heart of a player. Not there for nobody. */
export function useHeartCount(player: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ChartService, transport), [transport]);
  const filter = `favorited_by(${quote(player)})`;
  const { data } = useQuery({
    queryKey: ["hearts", player, "count"],
    enabled: player !== "",
    queryFn: async ({ signal }) => (await client.listCharts({ filter, maxPageSize: 1 }, { signal })).totalSize,
  });
  return data;
}
