import { useQuery } from "@connectrpc/connect-query";

import { LARGEST_PAGE } from "@/api/all-pages";
import type { HealthIssue } from "@/gen/api/grooverr/v1/health_issue_pb";
import { HealthIssueService } from "@/gen/api/grooverr/v1/health_issue_service_pb";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";

const ASK_AGAIN_MS = 60_000;
/** A download that failed shows with the downloads, and only there (ADR-0049). */
const NO_DOWNLOADS = 'resource == null || !resource.startsWith("downloads/")';

/** Something still works as well as it can, and it can stay so for years. So it is no reason for a sign on each page. */
function isNote({ problem }: HealthIssue): boolean {
  return problem?.reason === Problem_Reason.SONGS_IGNORED;
}

/** What a person must correct, and what is only good to know. */
export function useHealth() {
  const { data, error } = useQuery(
    HealthIssueService.method.listHealthIssues,
    { maxPageSize: LARGEST_PAGE, filter: NO_DOWNLOADS },
    { refetchInterval: ASK_AGAIN_MS },
  );
  const all = data?.results;
  return { problems: all?.filter((issue) => !isNote(issue)), notes: all?.filter(isNote), error };
}
