import { Link } from "@tanstack/react-router";
import { RefreshCwIcon } from "lucide-react";

import { ErrorNotice } from "@/components/notice";
import { Sign } from "@/components/sign";
import { JobLine } from "@/settings/job-line";
import { useLatestJobs, useRunningJobs } from "@/settings/use-jobs";

/** What Grooverr does by itself. It is only there while something goes on (ADR-0050). */
export function JobsSign() {
  const { jobs } = useRunningJobs();
  return (
    <Sign name="Background work" icon={RefreshCwIcon} isThere={jobs.length > 0}>
      {jobs.length === 0 ? (
        <p className="text-muted-foreground">All is done.</p>
      ) : (
        <ul aria-label="Now" className="-mx-3 divide-y border-y">
          {jobs.map((job) => (
            <JobLine key={job.path} job={job} />
          ))}
        </ul>
      )}
      <Latest />
      <Link to="/settings/jobs" className="w-fit text-primary underline-offset-4 hover:underline">
        All background work
      </Link>
    </Sign>
  );
}

/** Only an open panel asks for these. */
function Latest() {
  const { jobs = [], error } = useLatestJobs();
  if (error) return <ErrorNotice error={error} />;
  if (jobs.length === 0) return null;
  return (
    <section className="grid gap-1">
      <h3 className="font-display text-muted-foreground">Before</h3>
      <ul aria-label="Before" className="-mx-3 divide-y border-y">
        {jobs.map((job) => (
          <JobLine key={job.path} job={job} />
        ))}
      </ul>
    </section>
  );
}
