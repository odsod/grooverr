import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/charts/search";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { type Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import type { Series } from "@/gen/api/grooverr/v1/series_pb";
import { SeriesService } from "@/gen/api/grooverr/v1/series_service_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { bySong } from "@/songs/songs";

/** A series, or the packs that have none. */
export type PackGroup = { path: string; name: string; packs: Pack[] };

/** A library changes seldom, and each return to the tab would read all of it again. */
const STALE_MS = 5 * 60_000;

/** All packs, below their series. */
export function useLibrary() {
  const transport = useTransport();
  const packs = useMemo(() => createClient(PackService, transport), [transport]);
  const series = useMemo(() => createClient(SeriesService, transport), [transport]);
  return useQuery({
    queryKey: ["library"],
    staleTime: STALE_MS,
    queryFn: async ({ signal }) => {
      const request = { maxPageSize: LARGEST_PAGE };
      const [allPacks, allSeries] = await Promise.all([
        allPages((pageToken) => packs.listPacks({ ...request, orderBy: "sort_title", pageToken }, { signal })),
        allPages((pageToken) => series.listSeries({ ...request, pageToken }, { signal })),
      ]);
      return bySeries(allPacks, allSeries);
    },
  });
}

/** Series in the order of their names, where 2 comes before 10. Packs without one are last, and stay in their order. */
export function bySeries(packs: Pack[], series: Series[]): PackGroup[] {
  return series
    .toSorted((a, b) => a.displayName.localeCompare(b.displayName, "en", { numeric: true }))
    .map(({ path, displayName }) => ({ path, name: displayName }))
    .concat({ path: "", name: "No series" })
    .map((group) => ({ ...group, packs: packs.filter((pack) => pack.series === group.path) }))
    .filter((group) => group.packs.length > 0);
}

/** The songs of a pack with their charts for one pad. */
export function usePackSongs(pack: string) {
  const transport = useTransport();
  const songs = useMemo(() => createClient(SongService, transport), [transport]);
  const charts = useMemo(() => createClient(ChartService, transport), [transport]);
  return useQuery({
    queryKey: ["songs of pack", pack],
    staleTime: STALE_MS,
    queryFn: async ({ signal }) => {
      const filter = `steps_type == "DANCE_SINGLE" && in_song(${quote(`${pack}/songs/-`)})`;
      const [allSongs, allCharts] = await Promise.all([
        allPages((pageToken) => songs.listSongs({ parent: pack, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
        allPages((pageToken) => charts.listCharts({ filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
      ]);
      return bySong(allSongs, allCharts);
    },
  });
}
