import { createFileRoute } from "@tanstack/react-router";

import { ErrorNotice } from "@/components/notice";
import { Page } from "@/components/page";
import { useIsAdmin } from "@/playlists/use-can-change";
import { AddGame, AddSongFolder } from "@/settings/add-folder";
import { GameCard } from "@/settings/game-card";
import { LibraryCard } from "@/settings/library-card";
import { ReadOnlyNote } from "@/settings/read-only-note";
import { Section } from "@/settings/section";
import { SongFolderCard } from "@/settings/song-folder-card";
import { canWrite, useGameChanges, useGames } from "@/settings/use-games";
import { useLibraryChoice, useLibraryState } from "@/settings/use-library-state";
import { useSongFolderChanges, useSongFolders } from "@/settings/use-song-folders";

export const Route = createFileRoute("/_app/settings/library")({ component: GamesAndSongs });

/** The games and the song folders: if Grooverr can read and write them, how much is in each, and how to change them. */
function GamesAndSongs() {
  const library = useLibraryState();
  const games = useGames();
  const songFolders = useSongFolders();
  const choice = useLibraryChoice();
  const isAdmin = useIsAdmin();
  const error = library.error ?? games.error ?? songFolders.error ?? choice.error;
  const hasReadOnly =
    games.data.some(({ type, writable, problems }) => canWrite(type) && !writable && problems.length === 0) ||
    songFolders.data.some(({ writable, problems, refreshTime }) => refreshTime && !writable && problems.length === 0);
  return (
    <Page from="Settings" title="Games and songs">
      <div className="grid max-w-3xl grid-cols-1 content-start gap-6 overflow-y-auto">
        {error && <ErrorNotice error={error} />}
        {hasReadOnly && <ReadOnlyNote />}
        <SongFolders />
        <Games />
        {library.data && (
          <LibraryCard
            library={library.data}
            onChoice={isAdmin ? (chosen) => choice.mutate(chosen) : undefined}
          />
        )}
      </div>
    </Page>
  );
}

function SongFolders() {
  const { data: songFolders } = useSongFolders();
  const { refresh, save, remove } = useSongFolderChanges();
  const isAdmin = useIsAdmin();
  return (
    <Section
      title="Song folders"
      note={
        songFolders.length > 1
          ? "The packs of all of them are the library. Downloads go to the first one that can be written."
          : "All packs are in this folder. Grooverr finds new songs by itself, soon after they are there."
      }
    >
      {refresh.error && <ErrorNotice error={refresh.error} />}
      {songFolders.map((songFolder, index) => {
        const { path, position } = songFolder;
        return (
          <SongFolderCard
            key={path}
            songFolder={songFolder}
            onRefresh={() => refresh.mutate(path)}
            actions={
              isAdmin
                ? {
                    onMoveUp: index > 0 ? () => save.mutate({ path, position: position - 1 }) : undefined,
                    onRemove: () => remove.mutate(path),
                    isBusy: save.isPending || remove.isPending,
                    error: save.variables?.path === path ? save.error : remove.variables === path ? remove.error : null,
                  }
                : undefined
            }
          />
        );
      })}
      {isAdmin && <AddSongFolder />}
      <p className="text-muted-foreground">
        The game reads its own list of folders. To play the same songs in DeadSync, put a folder that is not its own in{" "}
        <code>AdditionalSongFoldersReadOnly</code> in <code>deadsync.ini</code>, with its path on the machine of the
        game.
      </p>
    </Section>
  );
}

function Games() {
  const { data: games } = useGames();
  const { save, remove } = useGameChanges();
  const isAdmin = useIsAdmin();
  return (
    <Section
      title="Games"
      note={
        games.length > 1
          ? "New courses, players and playlists for everybody go to the first one that can be written."
          : "The players, hearts, scores, courses and playlists come from here."
      }
    >
      {games.map((game, index) => {
        const { path, position } = game;
        return (
          <GameCard
            key={path}
            game={game}
            onCount={isAdmin ? (playsEnabled) => save.mutate({ path, game: { playsEnabled } }) : undefined}
            actions={
              isAdmin
                ? {
                    onMoveUp: index > 0 ? () => save.mutate({ path, game: { position: position - 1 } }) : undefined,
                    onRemove: () => remove.mutate(path),
                    isBusy: save.isPending || remove.isPending,
                    error: save.variables?.path === path ? save.error : remove.variables === path ? remove.error : null,
                  }
                : undefined
            }
          />
        );
      })}
      {isAdmin && <AddGame />}
    </Section>
  );
}
