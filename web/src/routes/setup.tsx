import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute, Navigate, redirect, useNavigate } from "@tanstack/react-router";

import { isSignedOut, meQuery } from "@/api/client";
import { Gate } from "@/components/gate";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { loadState } from "@/settings/load-state";
import { useDetected } from "@/settings/use-detected";
import { useGameChanges, useGameName, useGameProfiles, useGames } from "@/settings/use-games";
import { usePeopleChanges } from "@/settings/use-people";
import { useSongFolderChanges, useSongFolders } from "@/settings/use-song-folders";
import { type Chosen, FindStep } from "@/setup/find-step";
import { nextStep, stayNobody } from "@/setup/next-step";
import { WhoStep } from "@/setup/who-step";

export const Route = createFileRoute("/setup")({
  beforeLoad: async ({ context }) => {
    try {
      await loadState(context.queryClient);
    } catch (error) {
      if (isSignedOut(error)) throw redirect({ to: "/login", search: { next: "/setup" } });
      throw error;
    }
  },
  component: Setup,
});

/** What the first user says before the library shows: what to use, and who they are. */
function Setup() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: games } = useGames();
  const { data: songFolders } = useSongFolders();
  const { data: profiles } = useGameProfiles();
  const { add: addGame } = useGameChanges();
  const { add: addSongFolder } = useSongFolderChanges();
  const use = useMutation({
    // One after the other, so that the first one in the list is the default.
    mutationFn: async (chosen: Chosen) => {
      for (const { type, directory, displayName } of chosen.games)
        await addGame.mutateAsync({ type, directory, displayName });
      for (const { directory, displayName } of chosen.songFolders)
        await addSongFolder.mutateAsync({ ...(directory && { directory }), ...(displayName && { displayName }) });
    },
  });
  const step = nextStep({ me, games, songFolders, profiles });
  // Some are perhaps there already, and the rest is still to come.
  if (step === "find" || use.isPending || use.isError)
    return <Find onUse={(chosen) => use.mutate(chosen)} isBusy={use.isPending} error={use.error} />;
  if (step === "who") return <Who />;
  return <Navigate to="/library" replace />;
}

type FindProps = { onUse: (chosen: Chosen) => void; isBusy: boolean; error: unknown };

function Find(props: FindProps) {
  const { data, error, isFetching, refetch } = useDetected();
  const lookAgain = () => void refetch();
  if (data) return <FindStep detected={data} onLookAgain={lookAgain} {...props} isBusy={props.isBusy || isFetching} />;
  return (
    <Gate title="Looking for your games and songs">
      {error ? (
        <ErrorNotice
          error={error}
          action={
            <Button variant="outline" onClick={lookAgain}>
              Try again
            </Button>
          }
        />
      ) : (
        <Loading />
      )}
    </Gate>
  );
}

function Who() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: profiles } = useGameProfiles();
  const gameName = useGameName();
  const { setPlayer } = usePeopleChanges();
  const navigate = useNavigate();
  return (
    <WhoStep
      profiles={profiles}
      gameName={gameName}
      isBusy={setPlayer.isPending}
      error={setPlayer.error}
      onChoose={(player) => {
        if (player !== "") {
          setPlayer.mutate({ user: me, player });
          return;
        }
        stayNobody(me.path);
        void navigate({ to: "/library", replace: true });
      }}
    />
  );
}
