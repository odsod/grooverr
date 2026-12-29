import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { type Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import type { Series } from "@/gen/api/grooverr/v1/series_pb";
import { SeriesService } from "@/gen/api/grooverr/v1/series_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { showsSeriesNumbers } from "@/library/series-numbers";
import { usePlayStyle } from "@/songs/play-style";
import { useSongs } from "@/songs/use-songs";

/** A series, or the packs that have none. */
export type PackGroup = { path: string; name: string; packs: Pack[] };

/** A library changes seldom, and each return to the tab would read all of it again. */
const STALE_MS = 5 * 60_000;

/** All packs, below their series. */
export function useLibrary() {
  const transport = useTransport();
  const packs = useMemo(() => createClient(PackService, transport), [transport]);
  const series = useMemo(() => createClient(SeriesService, transport), [transport]);
  const withNumbers = showsSeriesNumbers();
  return useQuery({
    queryKey: ["library", withNumbers],
    staleTime: STALE_MS,
    queryFn: async ({ signal }) => {
      const request = { maxPageSize: LARGEST_PAGE };
      const [allPacks, allSeries] = await Promise.all([
        allPages((pageToken) => packs.listPacks({ ...request, orderBy: "sort_title", pageToken }, { signal })),
        allPages((pageToken) => series.listSeries({ ...request, pageToken }, { signal })),
      ]);
      return bySeries(allPacks, allSeries, withNumbers);
    },
  });
}

/** Only the packs that have charts of a style. */
export function ofStyle(groups: PackGroup[], stepsType: StepsType): PackGroup[] {
  return groups
    .map((group) => ({ ...group, packs: group.packs.filter((pack) => songsOfStyle(pack, stepsType) > 0) }))
    .filter((group) => group.packs.length > 0);
}

/** How many songs of a pack have charts of a style. */
export function songsOfStyle({ stepsTypeCounts }: Pack, stepsType: StepsType): number {
  return stepsTypeCounts.find((each) => each.stepsType === stepsType)?.songCount ?? 0;
}

/** The game sorts series by name only, so a person can put a number first, such as `1 Classics`. It is only for the order. */
function withoutNumber(name: string): string {
  return name.replace(/^\d+\s+(?=\S)/, "");
}

/** Series in the order of their names, where 2 comes before 10. Packs without one are last, and stay in their order. */
export function bySeries(packs: Pack[], series: Series[], withNumbers = false): PackGroup[] {
  return series
    .toSorted((a, b) => a.displayName.localeCompare(b.displayName, "en", { numeric: true }))
    .map(({ path, displayName }) => ({ path, name: withNumbers ? displayName : withoutNumber(displayName) }))
    .concat({ path: "", name: "No series" })
    .map((group) => ({ ...group, packs: packs.filter((pack) => pack.series === group.path) }))
    .filter((group) => group.packs.length > 0);
}

/** The songs of a pack that have charts of the chosen style, with those. */
export function usePackSongs(pack: string) {
  const { style, stepsType } = usePlayStyle();
  const isOfStyle = `steps_type == ${quote(StepsType[stepsType])}`;
  return useSongs({
    key: ["songs of pack", pack, style],
    songs: { parent: pack, filter: `steps.exists(s, s.${isOfStyle})` },
    charts: `${isOfStyle} && in_song(${quote(`${pack}/songs/-`)})`,
    staleTime: STALE_MS,
  });
}
