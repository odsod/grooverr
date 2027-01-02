import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { Library_State } from "@/gen/api/grooverr/v1/library_pb";
import { type Pack, Pack_View } from "@/gen/api/grooverr/v1/pack_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import type { Series } from "@/gen/api/grooverr/v1/series_pb";
import { SeriesService } from "@/gen/api/grooverr/v1/series_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { showsSeriesNumbers } from "@/library/series-numbers";
import { useLibraryState } from "@/settings/use-library-state";
import { usePlayStyle } from "@/songs/play-style";
import { useSongs } from "@/songs/use-songs";

/** A series, or the packs that have none. */
export type PackGroup = { path: string; name: string; packs: Pack[] };

/** A library changes seldom, and each return to the tab would read all of it again. */
const STALE_MS = 5 * 60_000;
const FIRST_READ_MS = 3000;

/** All packs, below their series. */
export function useLibrary() {
  const transport = useTransport();
  const packs = useMemo(() => createClient(PackService, transport), [transport]);
  const series = useMemo(() => createClient(SeriesService, transport), [transport]);
  const withNumbers = showsSeriesNumbers();
  const isFirstRead = useLibraryState().data?.state === Library_State.CREATING;
  return useQuery({
    queryKey: ["library", withNumbers],
    // The first packs show while Grooverr still reads the others.
    refetchInterval: isFirstRead ? FIRST_READ_MS : false,
    staleTime: STALE_MS,
    queryFn: async ({ signal }) => {
      const request = { maxPageSize: LARGEST_PAGE };
      const [allPacks, allSeries] = await Promise.all([
        allPages((pageToken) =>
          packs.listPacks({ ...request, orderBy: "sort_title", view: Pack_View.FULL, pageToken }, { signal }),
        ),
        allPages((pageToken) => series.listSeries({ ...request, pageToken }, { signal })),
      ]);
      return bySeries(allPacks, allSeries, withNumbers);
    },
  });
}

type PacksAsked = { filter?: string | undefined; orderBy?: string | undefined };

/** The paths of the packs that fit a filter, or of all in another order, such as `-size_bytes`. Nothing is read without one of them. */
export function usePackPaths({ filter = "", orderBy = "" }: PacksAsked) {
  const transport = useTransport();
  const packs = useMemo(() => createClient(PackService, transport), [transport]);
  return useQuery({
    queryKey: ["library", "packs by", filter, orderBy],
    staleTime: STALE_MS,
    enabled: filter !== "" || orderBy !== "",
    // What was found stays until the new answer is there.
    placeholderData: keepPreviousData,
    queryFn: ({ signal }) =>
      allPages((pageToken) => packs.listPacks({ maxPageSize: LARGEST_PAGE, filter, orderBy, pageToken }, { signal })),
    select: (ordered) => ordered.map(({ path }) => path),
  });
}

/** The packs that have charts of a style, and those of which no song can be read, because else nobody sees them. */
export function ofStyle(groups: PackGroup[], stepsType: StepsType): PackGroup[] {
  return groups
    .map((group) => ({ ...group, packs: group.packs.filter((pack) => songsOfStyle(pack, stepsType) > 0) }))
    .filter((group) => group.packs.length > 0);
}

function hasNoSteps({ stepsTypeCounts, songCount }: Pack): boolean {
  return stepsTypeCounts.length === 0 && songCount > 0;
}

/** How many songs of a pack have charts of a style, or how many cannot be read if that is so for all. */
export function songsOfStyle(pack: Pack, stepsType: StepsType): number {
  const { stepsTypeCounts, songCount } = pack;
  if (hasNoSteps(pack)) return songCount;
  return stepsTypeCounts.find((each) => each.stepsType === stepsType)?.songCount ?? 0;
}

/** Series in the order of the game, as the server gives them. Packs without one are last, and stay in their order. */
export function bySeries(packs: Pack[], series: Series[], withNumbers = false): PackGroup[] {
  return series
    .map(({ path, displayName, position }) => ({
      path,
      name: withNumbers && position > 0 ? `${String(position)} ${displayName}` : displayName,
    }))
    .concat({ path: "", name: "No series" })
    .map((group) => ({ ...group, packs: packs.filter((pack) => pack.series === group.path) }))
    .filter((group) => group.packs.length > 0);
}

/** The songs of a pack that have charts of the chosen style, with those. And the songs that cannot be read, to say why. */
export function usePackSongs(pack: string) {
  const { style, stepsType } = usePlayStyle();
  const isOfStyle = `steps_type == ${quote(StepsType[stepsType])}`;
  return useSongs({
    key: ["songs of pack", pack, style],
    songs: { parent: pack, filter: `steps.exists(s, s.${isOfStyle}) || !steps.exists(s, s.level >= 0)` },
    charts: `${isOfStyle} && in_song(${quote(`${pack}/songs/-`)})`,
    staleTime: STALE_MS,
  });
}
