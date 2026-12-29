import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { useState } from "react";

import { meQuery } from "@/api/client";
import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import type { Folder } from "@/gen/api/grooverr/v1/folder_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { FolderCard } from "@/settings/folder-card";
import { useFolderChanges, useFolders } from "@/settings/use-folders";

export const Route = createFileRoute("/_app/settings/folders")({ component: Folders });

/** The folders with songs that Grooverr reads. All together are the library. */
function Folders() {
  const { data: me } = useSuspenseQuery(meQuery);
  const isAdmin = me.role === Role.ADMIN;
  const folders = useFolders();
  const { add, refresh, remove } = useFolderChanges();
  const [removed, setRemoved] = useState<Folder>();
  const error = folders.error ?? refresh.error ?? remove.error;
  return (
    <Page from="Settings" title="Folders">
      <div className="grid max-w-3xl content-start gap-3 overflow-y-auto">
        <p className="text-muted-foreground">
          All folders together are the library. Grooverr finds new songs by itself, soon after they are there.
        </p>
        {error && <ErrorNotice error={error} />}
        {folders.isPending && <Loading />}
        {removed && (
          <output className="flex items-center justify-between gap-3 rounded-lg border bg-card py-1.5 pr-2 pl-4">
            <span className="wrap-anywhere">
              Removed {removed.directory} from the library. Its files stay as they are.
            </span>
            <Button
              variant="outline"
              disabled={add.isPending}
              onClick={() => add.mutate(removed.directory, { onSuccess: () => setRemoved(undefined) })}
            >
              Undo
            </Button>
          </output>
        )}
        {folders.data?.length === 0 && <Notice title="No folders">Add the folder that has your packs.</Notice>}
        <ul aria-label="Folders" className="grid gap-3">
          {folders.data?.map((folder) => (
            <FolderCard
              key={folder.path}
              folder={folder}
              onRefresh={() => refresh.mutate(folder.path)}
              onRemove={isAdmin ? () => remove.mutate(folder, { onSuccess: () => setRemoved(folder) }) : undefined}
            />
          ))}
        </ul>
        <AddFolder isAdmin={isAdmin} add={add} />
        <section className="grid gap-1 text-muted-foreground">
          <h2 className="font-display text-base text-foreground">In the game</h2>
          <p>
            The game reads its own list of folders. To play the same songs, put each folder in{" "}
            <code>AdditionalSongFoldersReadOnly</code> in <code>deadsync.ini</code>, with its path on the machine of the
            game.
          </p>
        </section>
      </div>
    </Page>
  );
}

type AddFolderProps = { isAdmin: boolean; add: ReturnType<typeof useFolderChanges>["add"] };

function AddFolder({ isAdmin, add }: AddFolderProps) {
  const problem = fieldErrors(add.error)["folder.directory"];
  return (
    <form
      className="grid gap-3 rounded-lg border border-dashed p-3"
      onSubmit={(event) => {
        event.preventDefault();
        const form = event.currentTarget;
        // A path that a person copies often ends with a slash.
        const directory = textOf(new FormData(form), "directory").trim().replace(/\/+$/, "");
        add.mutate(directory, { onSuccess: () => form.reset() });
      }}
    >
      <Field
        label="Add a folder"
        name="directory"
        placeholder="/data/packs"
        hint={
          isAdmin ? "The full path on the server. In a container, the path inside it." : "Only an Admin can add one."
        }
        error={problem}
        required
        disabled={!isAdmin}
        autoComplete="off"
      />
      {add.error && problem === undefined && <ErrorNotice error={add.error} />}
      <Button type="submit" disabled={!isAdmin || add.isPending} className="justify-self-end">
        Add
      </Button>
    </form>
  );
}
