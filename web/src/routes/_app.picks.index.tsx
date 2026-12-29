import { createFileRoute, Link } from "@tanstack/react-router";
import { HeartIcon, ListMusicIcon, PlusIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

import { counted } from "@/components/counted";
import { Fold, useClosed } from "@/components/fold";
import { ErrorNotice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import type { Playlist } from "@/gen/api/grooverr/v1/playlist_pb";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { NewPlaylist } from "@/playlists/new-playlist";
import { useCanChange } from "@/playlists/use-can-change";
import { useHeartCount, usePlaylists } from "@/playlists/use-playlists";

export const Route = createFileRoute("/_app/picks/")({ component: Picks });

/** What a player chose: hearts and playlists, with the playlists for everybody. */
function Picks() {
  const player = useChosenPlayer();
  const { data: playlists, error, refetch } = usePlaylists(player);
  const hearts = useHeartCount(player);
  const canChange = useCanChange();
  const navigate = Route.useNavigate();
  const [isNew, setIsNew] = useState(false);
  const { closed, toggle } = useClosed("closed-picks");
  const fold = (name: string, lists: Playlist[]) => ({
    name,
    note: counted(lists.length, "playlist"),
    isOpen: !closed.includes(name),
    onToggle: () => toggle(name),
  });
  return (
    <Page
      title="Picks"
      tools={
        <>
          <PlayerMenu />
          {canChange(player) && (
            <Button variant="outline" className="ml-auto" onClick={() => setIsNew(true)}>
              <PlusIcon />
              New playlist
            </Button>
          )}
        </>
      }
    >
      {error && (
        <ErrorNotice
          error={error}
          action={
            <Button variant="outline" onClick={() => void refetch()}>
              Try again
            </Button>
          }
        />
      )}
      {isNew && (
        <Dialog open onOpenChange={() => setIsNew(false)}>
          <DialogContent title="New playlist">
            <NewPlaylist
              player={player}
              onMade={(path) =>
                void navigate({
                  to: "/picks/playlists/$playlist",
                  params: { playlist: path.slice("playlists/".length) },
                })
              }
            />
          </DialogContent>
        </Dialog>
      )}
      {!playlists && !error && <Loading />}
      {playlists && (
        <ListBox>
          {player === "" ? (
            <p className="border-b px-4 py-3 text-muted-foreground">
              You have no player, so you have no hearts and no playlists of your own.
            </p>
          ) : (
            <>
              <Link to="/picks/hearts" className={ROW}>
                <HeartIcon className="size-5 fill-current text-heart" />
                <RowText name="Hearts" note={hearts !== undefined && counted(hearts, "chart")} />
              </Link>
              <Fold {...fold("Playlists", playlists.own)}>
                <Rows playlists={playlists.own} />
              </Fold>
            </>
          )}
          {playlists.shared.length > 0 && (
            <Fold {...fold("Playlists for everybody", playlists.shared)}>
              <Rows playlists={playlists.shared} />
            </Fold>
          )}
        </ListBox>
      )}
    </Page>
  );
}

const ROW =
  "wheel flex h-12 items-center gap-3 border-b px-4 outline-none hover:bg-muted focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring";

function RowText({ name, note }: { name: string; note: ReactNode }) {
  return (
    <>
      <span className="min-w-0 flex-1 truncate font-medium">{name}</span>
      <span className="text-muted-foreground tabular-nums">{note}</span>
    </>
  );
}

function Rows({ playlists }: { playlists: Playlist[] }) {
  if (playlists.length === 0) return <li className="border-b px-4 py-3 text-muted-foreground">No playlists yet.</li>;
  return playlists.map(({ path, displayName, songCount }) => (
    <li key={path}>
      <Link to="/picks/playlists/$playlist" params={{ playlist: path.slice("playlists/".length) }} className={ROW}>
        <ListMusicIcon className="size-5 text-muted-foreground" />
        <RowText name={displayName} note={counted(songCount, "song")} />
      </Link>
    </li>
  ));
}
