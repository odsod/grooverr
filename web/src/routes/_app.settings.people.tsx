import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { cn } from "cn";

import { meQuery } from "@/api/client";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { AddPerson } from "@/settings/add-person";
import { PersonLine } from "@/settings/person-line";
import { BOX, Section } from "@/settings/section";
import { usePeople, usePeopleChanges } from "@/settings/use-people";

export const Route = createFileRoute("/_app/settings/people")({ component: People });

/** Who can use Grooverr, and what each of them can do. */
function People() {
  const { data: me } = useSuspenseQuery(meQuery);
  return (
    <Page from="Settings" title="People">
      {me.role === Role.ADMIN ? (
        <PeopleOf me={me.path} />
      ) : (
        <Notice title="Only for an Admin">An Admin adds people, and says what each of them can do.</Notice>
      )}
    </Page>
  );
}

function PeopleOf({ me }: { me: string }) {
  const { data, error, isPending } = usePeople();
  const changes = usePeopleChanges();
  const failed = error ?? changes.setRole.error ?? changes.setPlayer.error ?? changes.remove.error;
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div className="grid max-w-3xl gap-6">
        <p className="text-muted-foreground">
          A Member changes their own lists and the lists for everybody. An Editor also changes the lists of others and
          the courses, and gets and corrects songs. An Admin also deletes songs and changes the settings.
        </p>
        {failed && <ErrorNotice error={failed} />}
        {isPending && <Loading />}
        {data && (
          <>
            <ul aria-label="People" className={cn(BOX, "divide-y")}>
              {data.users.map((user) => (
                <PersonLine
                  key={user.path}
                  user={user}
                  players={data.players}
                  isMe={user.path === me}
                  changes={changes}
                />
              ))}
            </ul>
            <Section title="Add somebody">
              <AddPerson players={data.players} add={changes.add} />
            </Section>
          </>
        )}
      </div>
    </div>
  );
}
