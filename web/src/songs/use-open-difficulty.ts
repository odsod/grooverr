import { createConnectQueryKey, useTransport } from "@connectrpc/connect-query";
import { useQueryClient } from "@tanstack/react-query";

import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import type { OpenSearch } from "@/songs/open-search";

/** Reads the difficulty of the open chart, at the moment of a press. Many rows ask, and none must draw again for it. */
export function useOpenDifficulty({ chart, song }: OpenSearch) {
  const queryClient = useQueryClient();
  const transport = useTransport();
  return () => {
    if (chart === undefined) return undefined;
    const schema = ChartService.method.getChart;
    const key = createConnectQueryKey({ schema, input: { path: chart }, transport, cardinality: "finite" });
    const steps = queryClient.getQueryData(key)?.steps;
    return (steps?.find((each) => each.song === song) ?? steps?.[0])?.difficulty;
  };
}
