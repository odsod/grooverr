import { useInfiniteQuery, useQuery } from "@connectrpc/connect-query";

import { type Job, Job_State } from "@/gen/api/grooverr/v1/job_pb";
import { JobService } from "@/gen/api/grooverr/v1/job_service_pb";

const BUSY_MS = 2000;
const QUIET_MS = 30_000;
const PAGE_SIZE = 50;
/** As many as fit in the panel of the sign. */
const LATEST = 5;

function isRunning({ state }: Job): boolean {
  return state === Job_State.RUNNING;
}

/** What Grooverr does now. */
export function useRunningJobs() {
  const { data, error } = useQuery(
    JobService.method.listJobs,
    { filter: 'state == "RUNNING"' },
    { refetchInterval: ({ state }) => (state.data?.results.length ? BUSY_MS : QUIET_MS) },
  );
  return { jobs: data?.results ?? [], error };
}

/** The last ones that ended. */
export function useLatestJobs() {
  const { data, error } = useQuery(
    JobService.method.listJobs,
    { filter: 'state != "RUNNING"', maxPageSize: LATEST },
    { refetchInterval: BUSY_MS },
  );
  return { jobs: data?.results, error };
}

/** All that Grooverr keeps, the newest first. */
export function useAllJobs() {
  return useInfiniteQuery(
    JobService.method.listJobs,
    { maxPageSize: PAGE_SIZE, pageToken: "" },
    {
      pageParamKey: "pageToken",
      getNextPageParam: ({ nextPageToken }) => nextPageToken || undefined,
      refetchInterval: ({ state }) =>
        state.data?.pages.some(({ results }) => results.some(isRunning)) ? BUSY_MS : QUIET_MS,
    },
  );
}
