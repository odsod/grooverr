import { useState } from "react";

import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { useOtherPlayer } from "@/players/player-menu";
import { GameSelect } from "@/playlists/game-select";
import { nameProblem } from "@/playlists/name-problem";
import { useWritableGames } from "@/playlists/use-can-change";
import { useCreatePlaylist } from "@/playlists/use-playlists";

type NewPlaylistProps = {
  /** Whose it is. Empty for somebody without a player, who can only make one for everybody. */
  player: string;
  /** What it could be called. */
  name?: string;
  /** The first songs. */
  songs?: string[];
  onMade: (path: string) => void;
};

/** Makes a playlist, with or without its first songs. */
export function NewPlaylist({ player, name, songs = [], onMade }: NewPlaylistProps) {
  const create = useCreatePlaylist();
  const other = useOtherPlayer(player);
  const [isShared, setIsShared] = useState(player === "");
  const games = useWritableGames();
  const problem = nameProblem(create.error);
  // Said only if it is not your own.
  const whose = isShared ? "It is for everybody." : other && `It is for ${other}.`;
  return (
    <form
      className="grid gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        const displayName = textOf(form, "name").trim();
        const game = form.get("game");
        const entries = songs.map((song) => ({ line: { case: "song" as const, value: song } }));
        const playlist = {
          displayName,
          ...(!isShared && { player }),
          ...(typeof game === "string" && { game }),
          sections: [{ entries }],
        };
        create.mutate(playlist, { onSuccess: ({ path }) => onMade(path) });
      }}
    >
      <Field
        label="Name of the new playlist"
        name="name"
        defaultValue={name}
        required
        autoComplete="off"
        error={problem}
        {...(whose && { hint: whose })}
      />
      {player !== "" && (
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
      <GameSelect games={games(isShared ? "" : player)} />
      {create.error && problem === undefined && <ErrorNotice error={create.error} />}
      <Button type="submit" disabled={create.isPending} className="justify-self-end">
        Make the playlist
      </Button>
    </form>
  );
}
