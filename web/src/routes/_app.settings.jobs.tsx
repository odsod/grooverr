import { createFileRoute } from "@tanstack/react-router";

import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { JobLine } from "@/settings/job-line";
import { useAllJobs } from "@/settings/use-jobs";

export const Route = createFileRoute("/_app/settings/jobs")({ component: Jobs });

/** What Grooverr did by itself in the last 30 days. */
function Jobs() {
  const { data, error, isPending, hasNextPage, isFetchingNextPage, fetchNextPage } = useAllJobs();
  const jobs = data?.pages.flatMap(({ results }) => results) ?? [];
  return (
    <Page from="Settings" title="Background work">
      {error && <ErrorNotice error={error} />}
      {isPending && <Loading />}
      {data && jobs.length === 0 && (
        <Notice title="Nothing yet">When Grooverr reads the library or a site, it shows here for 30 days.</Notice>
      )}
      {jobs.length > 0 && (
        <ListBox>
          <ul aria-label="Background work" className="divide-y border-b">
            {jobs.map((job) => (
              <JobLine key={job.path} job={job} />
            ))}
          </ul>
          {hasNextPage && (
            <Button
              variant="ghost"
              className="w-full"
              disabled={isFetchingNextPage}
              onClick={() => void fetchNextPage()}
            >
              Show more
            </Button>
          )}
        </ListBox>
      )}
    </Page>
  );
}
