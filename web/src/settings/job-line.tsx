import { timestampDate, timestampMs } from "@bufbuild/protobuf/wkt";

import { useSiteNames } from "@/discover/use-catalogue";
import { type Job, Job_State, Job_Type } from "@/gen/api/grooverr/v1/job_pb";
import { durationText, resultText } from "@/settings/job-words";

/** One thing that Grooverr does or did by itself: what, how far or how it ended, when and how long. */
export function JobLine({ job }: { job: Job }) {
  const nameOf = useSiteNames();
  const { type, state, resource, problems, requested, createTime, endTime } = job;
  const start = createTime && timestampDate(createTime);
  const what = type === Job_Type.LIBRARY_REFRESH ? "the library" : nameOf(resource);
  return (
    <li className="flex flex-wrap items-baseline gap-x-4 px-3 py-2">
      <div className="min-w-60 flex-1 wrap-anywhere">
        <p>
          <span className="font-medium">
            {state === Job_State.RUNNING ? "Reading" : "Read"} {what}
          </span>
          {requested && <span className="text-muted-foreground"> because somebody asked</span>}
        </p>
        <p className="text-muted-foreground tabular-nums">{resultText(job)}</p>
        {problems.map(({ message }) => (
          <p key={message} className="text-sm text-destructive">
            {message}
          </p>
        ))}
      </div>
      <p className="text-xs text-muted-foreground tabular-nums">
        {start && (
          <time dateTime={start.toISOString()}>
            {start.toLocaleString("sv", { dateStyle: "short", timeStyle: "short" })}
          </time>
        )}
        {createTime && endTime && ` · ${durationText(timestampMs(endTime) - timestampMs(createTime))}`}
      </p>
    </li>
  );
}
