import { useNavigate } from "@tanstack/react-router";
import { EllipsisIcon } from "lucide-react";
import { useState } from "react";

import { counted } from "@/components/counted";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { Playlist } from "@/gen/api/grooverr/v1/playlist_pb";
import { nameProblem } from "@/playlists/name-problem";
import { useDeletePlaylist, useRenamePlaylist } from "@/playlists/use-playlists";

/** What concerns the whole list: its name, and to delete it. */
export function PlaylistMenu({ playlist }: { playlist: Playlist }) {
  const [dialog, setDialog] = useState<"rename" | "delete">();
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="outline" size="icon" aria-label="More">
            <EllipsisIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setDialog("rename")}>Rename</DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setDialog("delete")}>Delete</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Dialog open={dialog !== undefined} onOpenChange={() => setDialog(undefined)}>
        {dialog === "rename" && <Rename playlist={playlist} />}
        {dialog === "delete" && <Delete playlist={playlist} />}
      </Dialog>
    </>
  );
}

function Rename({ playlist: { path, displayName } }: { playlist: Playlist }) {
  const navigate = useNavigate();
  const rename = useRenamePlaylist();
  const problem = nameProblem(rename.error);
  return (
    <DialogContent title="Rename the playlist">
      <form
        className="grid gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          const name = textOf(new FormData(event.currentTarget), "name").trim();
          rename.mutate(
            { path, displayName: name },
            {
              // The path is made from the name, so the page moves too.
              onSuccess: (renamed) =>
                void navigate({
                  to: "/picks/playlists/$playlist",
                  params: { playlist: renamed.path.slice("playlists/".length) },
                  replace: true,
                }),
            },
          );
        }}
      >
        <Field label="Name" name="name" defaultValue={displayName} required autoComplete="off" error={problem} />
        {rename.error && problem === undefined && <ErrorNotice error={rename.error} />}
        <Button type="submit" disabled={rename.isPending} className="justify-self-end">
          Rename
        </Button>
      </form>
    </DialogContent>
  );
}

/** A deleted list cannot come back, so this asks first (ADR-0033). */
function Delete({ playlist: { path, displayName, songCount } }: { playlist: Playlist }) {
  const navigate = useNavigate();
  const remove = useDeletePlaylist();
  return (
    <DialogContent title={`Delete ${displayName}?`}>
      <p>
        The list of {counted(songCount, "song")} goes away, also in the game, and cannot come back. The songs stay in
        the library.
      </p>
      {remove.error && <ErrorNotice error={remove.error} />}
      <Button
        className="justify-self-end"
        disabled={remove.isPending}
        onClick={() => remove.mutate({ path }, { onSuccess: () => void navigate({ to: "/picks" }) })}
      >
        Delete the playlist
      </Button>
    </DialogContent>
  );
}
