import { createFileRoute } from "@tanstack/react-router";

import { ErrorNotice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { LibraryCard } from "@/settings/library-card";
import { useLibraryState, useRefreshLibrary } from "@/settings/use-library-state";

export const Route = createFileRoute("/_app/settings/library")({ component: LibraryState });

/** The directory with all songs: if Grooverr can read and write it, and how much is in it. */
function LibraryState() {
  const library = useLibraryState();
  const refresh = useRefreshLibrary();
  const error = library.error ?? refresh.error;
  return (
    <Page from="Settings" title="Library">
      <div className="grid max-w-3xl content-start gap-3 overflow-y-auto">
        <p className="text-muted-foreground">
          All packs are in this folder. Grooverr finds new songs by itself, soon after they are there.
        </p>
        {error && <ErrorNotice error={error} />}
        {library.isPending && <Loading />}
        {library.data && <LibraryCard library={library.data} onRefresh={() => refresh.mutate()} />}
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
