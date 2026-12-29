import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { keepPreviousData, useInfiniteQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { type LibrarySearch, songFilter } from "@/library/search";
import { usePlayStyle } from "@/songs/play-style";
import { bySong } from "@/songs/songs";

/** The songs of all packs that fit a search, with all their charts of the chosen style, so many at a time. */
export function useFoundSongs(search: LibrarySearch, count: number) {
  const transport = useTransport();
  const songs = useMemo(() => createClient(SongService, transport), [transport]);
  const charts = useMemo(() => createClient(ChartService, transport), [transport]);
  const { stepsType } = usePlayStyle();
  const filter = songFilter(search, stepsType);
  return useInfiniteQuery({
    queryKey: ["found songs", filter, count],
    initialPageParam: "",
    // What was found stays until the new answer is there.
    placeholderData: keepPreviousData,
    queryFn: async ({ pageParam, signal }) => {
      const request = { parent: "packs/-", filter, maxPageSize: count, pageToken: pageParam };
      const { results, totalSize, nextPageToken } = await songs.listSongs(request, { signal });
      const paths = results.map(({ path }) => quote(path)).join(", ");
      const ofSongs = `steps_type == ${quote(StepsType[stepsType])} && steps.exists(s, s.song in [${paths}])`;
      const found =
        results.length === 0
          ? []
          : await allPages((pageToken) =>
              charts.listCharts({ filter: ofSongs, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
            );
      return { songs: bySong(results, found), totalSize, nextPageToken };
    },
    getNextPageParam: (page) => page.nextPageToken || undefined,
  });
}
