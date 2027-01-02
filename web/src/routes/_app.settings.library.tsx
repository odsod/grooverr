import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";

import { meQuery } from "@/api/client";
import { ErrorNotice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { LibraryCard } from "@/settings/library-card";
import { SongFolderCard } from "@/settings/song-folder-card";
import { useLibraryChoice, useLibraryState } from "@/settings/use-library-state";
import { useRefreshSongFolder, useSongFolders } from "@/settings/use-song-folders";

export const Route = createFileRoute("/_app/settings/library")({ component: LibraryState });

/** The directories with all songs: if Grooverr can read and write them, and how much is in each. */
function LibraryState() {
  const library = useLibraryState();
  const songFolders = useSongFolders();
  const refresh = useRefreshSongFolder();
  const choice = useLibraryChoice();
  const { data: me } = useSuspenseQuery(meQuery);
  const error = library.error ?? songFolders.error ?? refresh.error ?? choice.error;
  return (
    <Page from="Settings" title="Library">
      <div className="grid max-w-3xl content-start gap-3 overflow-y-auto">
        <p className="text-muted-foreground">
          All packs are in this folder. Grooverr finds new songs by itself, soon after they are there.
        </p>
        {error && <ErrorNotice error={error} />}
        {songFolders.isPending && <Loading />}
        {songFolders.data?.map((songFolder) => (
          <SongFolderCard
            key={songFolder.path}
            songFolder={songFolder}
            onRefresh={() => refresh.mutate(songFolder.path)}
          />
        ))}
        {library.data && (
          <LibraryCard
            library={library.data}
            onChoice={me.role === Role.ADMIN ? (chosen) => choice.mutate(chosen) : undefined}
          />
        )}
        <section className="grid gap-1 text-muted-foreground">
          <h2 className="font-display text-base text-foreground">In the game</h2>
          <p>
            The game reads its own list of folders. To play the same songs, put this folder in{" "}
            <code>AdditionalSongFoldersReadOnly</code> in <code>deadsync.ini</code>, with its path on the machine of the
            game.
          </p>
        </section>
      </div>
    </Page>
  );
}
