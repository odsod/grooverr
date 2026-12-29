import { timestampDate } from "@bufbuild/protobuf/wkt";
import { createFileRoute } from "@tanstack/react-router";
import { UsersIcon } from "lucide-react";

import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { QuietChoice } from "@/components/quiet-choice";
import { Button } from "@/components/ui/button";
import type { Activity } from "@/gen/api/grooverr/v1/activity_pb";
import { keyName, wordsOf } from "@/settings/activity-words";
import { useActivities } from "@/settings/use-activities";
import { usePeople } from "@/settings/use-people";

type ActivitySearch = { by?: string | undefined };

export const Route = createFileRoute("/_app/settings/activity")({
  validateSearch: ({ by }: Record<string, unknown>): ActivitySearch => (typeof by === "string" ? { by } : {}),
  component: Activities,
});

/** Who changed what. */
function Activities() {
  const { by } = Route.useSearch();
  const navigate = Route.useNavigate();
  const { data: people } = usePeople();
  const { data, error, isPending, hasNextPage, isFetchingNextPage, fetchNextPage } = useActivities(by);
  const users = people?.users ?? [];
  // Somebody who is deleted since has only the name to log in with.
  const nameOf = (user: string) =>
    users.find(({ path }) => path === user)?.displayName ?? (user.replace("users/", "") || "Somebody");
  const all = data?.pages.flatMap(({ results }) => results) ?? [];
  return (
    <Page
      from="Settings"
      title="Activity"
      tools={
        users.length > 1 && (
          <QuietChoice
            icon={<UsersIcon />}
            all="Everybody"
            options={users.map(({ path, displayName }) => ({ value: path, name: displayName }))}
            value={by}
            onChange={(next) => void navigate({ search: { by: next }, replace: true })}
          />
        )
      }
    >
      {error && <ErrorNotice error={error} />}
      {isPending && <Loading />}
      {data && all.length === 0 && <Notice title="Nothing yet">What people and agents change shows here.</Notice>}
      {all.length > 0 && (
        <ListBox>
          <ul aria-label="Activity">
            {all.map((activity) => (
              <ActivityLine key={activity.path} activity={activity} who={nameOf(activity.user)} />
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

function ActivityLine({ activity, who }: { activity: Activity; who: string }) {
  const { apiKey, createTime } = activity;
  const { what, name, others } = wordsOf(activity);
  const time = createTime && timestampDate(createTime);
  const key = keyName(apiKey);
  return (
    <li className="flex flex-wrap items-baseline gap-x-4 border-b px-3 py-2">
      <p className="min-w-60 flex-1 wrap-anywhere">
        <span className="font-medium">{who}</span>
        {key !== "" && <span className="text-muted-foreground"> with the key {key}</span>} {what}{" "}
        <span className="font-medium">{name}</span>
        {others > 0 && <span className="text-muted-foreground"> and {others.toLocaleString("en")} more</span>}
      </p>
      {time && (
        <time dateTime={time.toISOString()} className="text-xs text-muted-foreground tabular-nums">
          {time.toLocaleString("sv", { dateStyle: "short", timeStyle: "short" })}
        </time>
      )}
    </li>
  );
}
