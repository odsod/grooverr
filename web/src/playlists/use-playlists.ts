import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { PlaylistService } from "@/gen/api/grooverr/v1/playlist_service_pb";
import { useSongs } from "@/songs/use-songs";

/** The playlists that a player sees in the game: their own, and those for everybody. */
export function usePlaylists(player: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlaylistService, transport), [transport]);
  return useQuery({
    queryKey: ["playlists", player],
    queryFn: async ({ signal }) => {
      const filter = player === "" ? "player == null" : `player == ${quote(player)} || player == null`;
      const all = await allPages((pageToken) =>
        client.listPlaylists({ filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
      );
      return { own: all.filter((each) => each.player !== ""), shared: all.filter((each) => each.player === "") };
    },
  });
}

/** The songs of a playlist. A line can name a copy of a song, so the copies are here too. */
export function usePlaylistSongs(playlist: string) {
  const filter = `in_playlist(${quote(playlist)})`;
  return useSongs({
    key: ["playlists", playlist, "songs"],
    songs: { parent: "packs/-", filter, includeCopies: true },
    charts: `steps_type == "DANCE_SINGLE" && ${filter}`,
  });
}

/** The songs on which a player has a heart, each only with the charts that have one. */
export function useHeartSongs(player: string) {
  const filter = `favorited_by(${quote(player)})`;
  return useSongs({ key: ["hearts", player, "songs"], songs: { parent: "packs/-", filter }, charts: filter });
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
