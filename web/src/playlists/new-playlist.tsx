import { useState } from "react";

import { fieldErrors, reasonOf } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";
import { useCanChange } from "@/playlists/use-can-change";
import { useCreatePlaylist } from "@/playlists/use-playlists";

type NewPlaylistProps = {
  /** Whose it is. Empty for somebody without a player, who can only make one for everybody. */
  player: string;
  /** The first song. */
  song?: string;
  onMade: (path: string) => void;
};

/** Makes a playlist, with or without a first song. */
export function NewPlaylist({ player, song, onMade }: NewPlaylistProps) {
  const create = useCreatePlaylist();
  const canShare = useCanChange()("");
  const [isShared, setIsShared] = useState(player === "");
  const isTaken = reasonOf(create.error) === ErrorReason.ALREADY_EXISTS;
  const problem = isTaken
    ? "There is a playlist with this name already. Choose another name."
    : fieldErrors(create.error)["playlist.display_name"];
  return (
    <form
      className="grid gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        const displayName = textOf(new FormData(event.currentTarget), "name").trim();
        const entries = song === undefined ? [] : [{ line: { case: "song" as const, value: song } }];
        const playlist = { displayName, ...(!isShared && { player }), sections: [{ entries }] };
        create.mutate(playlist, { onSuccess: ({ path }) => onMade(path) });
      }}
    >
      <Field label="Name of the new playlist" name="name" required autoComplete="off" error={problem} />
      {canShare && player !== "" && (
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={isShared}
            onChange={({ target }) => setIsShared(target.checked)}
            className="size-4 accent-primary"
          />
          For everybody
        </label>
      )}
      {create.error && problem === undefined && <ErrorNotice error={create.error} />}
      <Button type="submit" disabled={create.isPending} className="justify-self-end">
        Make the playlist
      </Button>
    </form>
  );
}
