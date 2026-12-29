import { createConnectQueryKey, useTransport } from "@connectrpc/connect-query";
import { useQueryClient } from "@tanstack/react-query";

import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";

/** Reads the difficulty of the open chart, at the moment of a press. Many rows ask, and none must draw again for it. */
export function useOpenDifficulty(open: string | undefined) {
  const queryClient = useQueryClient();
  const transport = useTransport();
  return () => {
    if (open === undefined) return undefined;
    const schema = ChartService.method.getChart;
    const key = createConnectQueryKey({ schema, input: { path: open }, transport, cardinality: "finite" });
    return queryClient.getQueryData(key)?.steps[0]?.difficulty;
  };
}
