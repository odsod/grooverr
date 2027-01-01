import { timestampDate } from "@bufbuild/protobuf/wkt";
import { cn } from "cn";
import { useState } from "react";

import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import type { Session } from "@/gen/api/grooverr/v1/session_pb";
import { BOX, Section } from "@/settings/section";
import { useLogins } from "@/settings/use-account";

/** Old ones stay until nobody has used them for long, so there can be many. */
const FEW = 5;

/** Where the user is logged in, the newest first. */
export function Logins() {
  const { logins, end } = useLogins();
  const [showsAll, setShowsAll] = useState(false);
  const others = logins.data?.others ?? [];
  const error = logins.error ?? end.error;
  return (
    <Section title="Logged in on">
      {error && <ErrorNotice error={error} />}
      {logins.isPending && <Loading />}
      {logins.data && (
        <ul className={cn(BOX, "divide-y")}>
          <li className="flex min-h-14 items-center gap-3 px-3">
            <LoginText login={logins.data.current} />
            <span className="text-primary">This browser</span>
          </li>
          {(showsAll ? others : others.slice(0, FEW)).map((login) => (
            <li key={login.path} className="flex min-h-14 items-center gap-3 px-3">
              <LoginText login={login} />
              <Button
                variant="outline"
                aria-label={`Log out ${nameOf(login)}, ${sinceOf(login)}`}
                disabled={end.isPending}
                onClick={() => end.mutate(login.path)}
              >
                Log out
              </Button>
            </li>
          ))}
        </ul>
      )}
      {!showsAll && others.length > FEW && (
        <Button variant="ghost" className="justify-self-start" onClick={() => setShowsAll(true)}>
          View all {others.length + 1}
        </Button>
      )}
    </Section>
  );
}

function nameOf({ displayName }: Session): string {
  return displayName || "Unknown browser";
}

function sinceOf({ createTime }: Session): string {
  if (!createTime) return "";
  return `since ${timestampDate(createTime).toLocaleString("sv", { dateStyle: "short", timeStyle: "short" })}`;
}

function LoginText({ login }: { login: Session }) {
  return (
    <div className="min-w-0 flex-1">
      <p className="truncate font-medium">{nameOf(login)}</p>
      <p className="text-xs text-muted-foreground tabular-nums first-letter:uppercase">{sinceOf(login)}</p>
    </div>
  );
}
