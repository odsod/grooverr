import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useInfiniteQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { quote } from "@/api/filter";
import { Activity_View } from "@/gen/api/grooverr/v1/activity_pb";
import { ActivityService } from "@/gen/api/grooverr/v1/activity_service_pb";

const PAGE_SIZE = 50;
/** The account page shows logins, and here they would hide all else. */
const NO_LOGINS = 'change_count > 0 && !(method in ["CreateSession", "DeleteSession"])';

/** What people and agents did, the newest first. `user` is for one of them only. */
export function useActivities(user: string | undefined) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ActivityService, transport), [transport]);
  const filter = user === undefined ? NO_LOGINS : `${NO_LOGINS} && user == ${quote(user)}`;
  return useInfiniteQuery({
    queryKey: ["activities", filter],
    initialPageParam: "",
    queryFn: ({ pageParam, signal }) =>
      client.listActivities(
        { filter, view: Activity_View.FULL, maxPageSize: PAGE_SIZE, pageToken: pageParam },
        { signal },
      ),
    getNextPageParam: ({ nextPageToken }) => nextPageToken || undefined,
  });
}
