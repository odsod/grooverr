import type { MessageInitShape } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { type ListSongsRequestSchema, SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { bySong } from "@/songs/songs";

type Songs = {
  /** So that a change can ask for them again. */
  key: readonly string[];
  songs: MessageInitShape<typeof ListSongsRequestSchema>;
  /** The `filter` of ListCharts that finds the charts of these songs. */
  charts: string;
  staleTime?: number;
};

/** All songs of a pack or a list, with their charts. */
export function useSongs({ key, songs, charts, staleTime }: Songs) {
  const transport = useTransport();
  const songClient = useMemo(() => createClient(SongService, transport), [transport]);
  const chartClient = useMemo(() => createClient(ChartService, transport), [transport]);
  return useQuery({
    queryKey: key,
    ...(staleTime !== undefined && { staleTime }),
    queryFn: async ({ signal }) => {
      const [allSongs, allCharts] = await Promise.all([
        allPages((pageToken) => songClient.listSongs({ ...songs, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
        allPages((pageToken) =>
          chartClient.listCharts({ filter: charts, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
        ),
      ]);
      return bySong(allSongs, allCharts);
    },
  });
}
