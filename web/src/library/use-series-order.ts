import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import type { Series } from "@/gen/api/grooverr/v1/series_pb";
import { SeriesService } from "@/gen/api/grooverr/v1/series_service_pb";

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(SeriesService, transport), [transport]);
}

/** All series, in the order of the game. */
export function useSeries() {
  const client = useClient();
  return useQuery({
    queryKey: ["library", "series"],
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listSeries({ maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
  });
}

/** The call for an order. Those that had a place and are not in it lose theirs. */
function requestFor(all: Series[], ordered: Series[]) {
  const isLeftOut = ({ path, position }: Series) => position > 0 && !ordered.some((series) => series.path === path);
  return {
    series: ordered.map(({ path }) => path),
    unorderedSeries: all.filter(isLeftOut).map(({ path }) => path),
  };
}

/** How many packs an order would change. This changes none. */
export function useOrderPreview(all: Series[], ordered: Series[]) {
  const client = useClient();
  const request = requestFor(all, ordered);
  return useQuery({
    queryKey: ["library", "order", request],
    queryFn: async ({ signal }) =>
      (await client.orderSeries({ ...request, validateOnly: true }, { signal })).changedPackCount,
    // The number stays while a person drags on.
    placeholderData: keepPreviousData,
  });
}

/** Writes an order into the files of the packs. */
export function useOrderSeries() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ all, ordered }: { all: Series[]; ordered: Series[] }) =>
      client.orderSeries(requestFor(all, ordered)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["library"] }),
  });
}
