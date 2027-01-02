import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { cn } from "cn";

import { meQuery } from "@/api/client";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { AddPerson } from "@/settings/add-person";
import { PersonLine } from "@/settings/person-line";
import { ProfileList } from "@/settings/profile-list";
import { BOX, Section } from "@/settings/section";
import { useGameChanges, useGameName, useGameProfiles, useGames } from "@/settings/use-games";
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
  const { data: games } = useGames();
  const { data: profiles } = useGameProfiles();
  const { setPlayer: join } = useGameChanges();
  const gameName = useGameName();
  const failed = error ?? changes.setRole.error ?? changes.setPlayer.error ?? changes.remove.error ?? join.error;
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
            {/* With one game, each player has one. */}
            {games.length > 1 && profiles.length > 0 && (
              <Section
                title="Players in the games"
                note="Who each player of a game is. Give two of them the same name here if they are one person: then their hearts, lists and scores are together."
              >
                <ProfileList
                  profiles={profiles}
                  players={data.players}
                  gameName={gameName}
                  disabled={join.isPending}
                  onChoose={(path, player) => join.mutate({ path, player })}
                />
              </Section>
            )}
          </>
        )}
      </div>
    </div>
  );
}
