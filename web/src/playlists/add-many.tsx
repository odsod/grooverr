import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useQuery } from "@tanstack/react-query";
import { CheckIcon, PlusIcon } from "lucide-react";
import { useMemo, useState } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { useChosenPlayer } from "@/players/player-menu";
import { NewPlaylist } from "@/playlists/new-playlist";
import { useCanChange, useCanMake } from "@/playlists/use-can-change";
import { useAddSongs, usePlaylists } from "@/playlists/use-playlists";
import { useGameName } from "@/settings/use-games";

/** What goes on a playlist: a whole pack, or one song of it. */
type AddManyProps = { name: string; pack: string; song?: string };

/** The button for what has just come into the library. */
export function AddManyButton(props: AddManyProps) {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <>
      <Button
        variant="ghost"
        size="icon"
        aria-label={`Put ${props.name} on a playlist`}
        title="Put it on a playlist"
        onClick={() => setIsOpen(true)}
      >
        <PlusIcon />
      </Button>
      <Dialog open={isOpen} onOpenChange={setIsOpen}>
        {isOpen && <AddMany {...props} />}
      </Dialog>
    </>
  );
}

function AddMany({ name, pack, song }: AddManyProps) {
  const packSongs = useSongPaths(pack, song === undefined);
  return <PutOnPlaylist name={name} songs={song === undefined ? packSongs.data : [song]} problem={packSongs.error} />;
}

type PutOnPlaylistProps = {
  /** What the songs are together, such as a pack. */
  name?: string;
  /** Not set until they are read. */
  songs: string[] | undefined;
  /** Why they cannot be read. */
  problem?: Error | null;
};

/** What is in the dialog: the playlists that this person can change, and a new one. */
export function PutOnPlaylist({ name, songs, problem = null }: PutOnPlaylistProps) {
  const player = useChosenPlayer();
  const lists = usePlaylists(player);
  const add = useAddSongs();
  const canChange = useCanChange();
  const canMake = useCanMake();
  const gameName = useGameName();
  const [done, setDone] = useState<string[]>([]);
  const [isNew, setIsNew] = useState(false);
  const error = add.error ?? lists.error ?? problem;
  const all = [...(lists.data?.own ?? []), ...(lists.data?.shared ?? [])].filter(canChange);
  return (
    <DialogContent title={name === undefined ? "Put them on a playlist" : "Put it on a playlist"}>
      <p className="wrap-anywhere">
        {name} {songs && <span className="text-muted-foreground">{counted(songs.length, "song")}</span>}
      </p>
      {error && <ErrorNotice error={error} />}
      {(lists.isPending || (!songs && !error)) && <Loading />}
      {songs && all.length > 0 && (
        <ul aria-label="Playlists">
          {all.map(({ path, displayName, songCount, player: owner, game }) => (
            <li key={path}>
              <Button
                variant="ghost"
                className="w-full justify-start px-2"
                disabled={add.isPending || done.includes(path)}
                onClick={() => add.mutate({ path, songs }, { onSuccess: () => setDone([...done, path]) })}
              >
                {done.includes(path) ? (
                  <CheckIcon className="text-primary" />
                ) : (
                  <PlusIcon className="text-muted-foreground" />
                )}
                <span className="min-w-0 flex-1 truncate text-left">{displayName}</span>
                <span className="text-sm text-muted-foreground tabular-nums">
                  {[owner === "" && "for everybody", gameName(game), counted(songCount, "song")]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </Button>
            </li>
          ))}
        </ul>
      )}
      {songs && isNew && (
        <NewPlaylist
          player={player}
          {...(name !== undefined && { name })}
          songs={songs}
          onMade={(path) => {
            setDone([...done, path]);
            setIsNew(false);
          }}
        />
      )}
      {songs && !isNew && canMake(player) && (
        <Button variant="outline" className="justify-self-start" onClick={() => setIsNew(true)}>
          <PlusIcon />
          New playlist
        </Button>
      )}
    </DialogContent>
  );
}

/** The songs of a pack, by title. */
function useSongPaths(pack: string, enabled: boolean) {
  const transport = useTransport();
  const client = useMemo(() => createClient(SongService, transport), [transport]);
  return useQuery({
    queryKey: ["song paths", pack],
    enabled,
    queryFn: async ({ signal }) => {
      const songs = await allPages((pageToken) =>
        client.listSongs({ parent: pack, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
      );
      return songs.map(({ path }) => path);
    },
  });
}
