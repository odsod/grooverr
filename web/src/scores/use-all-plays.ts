import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { PlayService } from "@/gen/api/grooverr/v1/play_service_pb";

/** All plays of a player, the last first. A person plays some hundreds in a year, and a few play thousands. */
export function useAllPlays(player: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(PlayService, transport), [transport]);
  return useQuery({
    queryKey: ["plays", player],
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listPlays({ parent: player, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
  });
}
