import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { ScoreService } from "@/gen/api/grooverr/v1/score_service_pb";

/** All plays of a player, the last first. A person plays some hundreds in a year. */
export function useAllScores(player: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ScoreService, transport), [transport]);
  return useQuery({
    queryKey: ["scores", player],
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listScores({ parent: player, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
  });
}
