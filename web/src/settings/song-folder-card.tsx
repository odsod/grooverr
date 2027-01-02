import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { Link } from "@tanstack/react-router";
import { FolderIcon, LoaderCircleIcon, RefreshCwIcon } from "lucide-react";
import { Fragment } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { sizeText } from "@/discover/format";
import { type SongFolder, SongFolderSchema } from "@/gen/api/grooverr/v1/song_folder_pb";
import { useIsAdmin } from "@/playlists/use-can-change";
import { FolderCard } from "@/settings/folder-card";
import { SongFolderForm } from "@/settings/song-folder-form";
import { isBusy, isReadOnly, useSongFolderChanges } from "@/settings/use-song-folders";

type SongFolderCardProps = { songFolder: SongFolder; isFirst: boolean };

/** A directory with packs: how much is in it, and what a person must correct. */
export function SongFolderCard({ songFolder, isFirst }: SongFolderCardProps) {
  const { path, position, displayName, directory, packCount, songCount, pendingSongCount } = songFolder;
  const { refreshTime, freeBytes, sizeBytes, problems } = songFolder;
  const busy = isBusy(songFolder);
  const { field } = SongFolderSchema;
  const isAdmin = useIsAdmin();
  const { refresh, save, remove } = useSongFolderChanges();
  const facts = [
    counted(packCount, "pack"),
    counted(songCount, "song"),
    isFieldSet(songFolder, field.sizeBytes) && (
      <Link
        to="/library"
        search={{ show: "packs", sort: "-size_bytes" }}
        title="The largest packs"
        className="rounded-sm text-primary outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
      >
        {sizeText(sizeBytes)}
      </Link>
    ),
    isFieldSet(songFolder, field.freeBytes) && `${sizeText(freeBytes)} free`,
    isReadOnly(songFolder) && "Read-only",
  ].filter(Boolean);
  return (
    <FolderCard
      icon={<FolderIcon />}
      name={displayName}
      directory={directory}
      facts={facts.map((fact, index) => (
        <Fragment key={index}>
          {index > 0 && " · "}
          {fact}
        </Fragment>
      ))}
      problems={problems}
      actions={
        isAdmin
          ? {
              onMoveUp: isFirst ? undefined : () => save.mutate({ path, position: position - 1 }),
              onRemove: () => remove.mutate(path),
              renderForm: (onDone) => <EditSongFolder songFolder={songFolder} onDone={onDone} />,
              isBusy: save.isPending || remove.isPending,
              error: save.error ?? remove.error,
            }
          : undefined
      }
      question="Its packs are then not in the library any more."
      button={
        <Button
          variant="ghost"
          size="icon"
          aria-label="Look for changes"
          title="Look for changes"
          disabled={busy}
          onClick={() => refresh.mutate(path)}
        >
          <RefreshCwIcon />
        </Button>
      }
    >
      {refresh.error && <ErrorNotice error={refresh.error} />}
      {busy && (
        <output className="flex items-center gap-2 text-primary tabular-nums">
          <LoaderCircleIcon className="size-4 animate-spin" />
          {pendingSongCount > 0 ? `${counted(pendingSongCount, "song")} left to read` : "Looking for changes"}
        </output>
      )}
      {refreshTime && !busy && (
        <p className="text-xs text-muted-foreground tabular-nums">
          Last read {timestampDate(refreshTime).toLocaleString("sv", { dateStyle: "short", timeStyle: "short" })}
        </p>
      )}
    </FolderCard>
  );
}

function EditSongFolder({ songFolder, onDone }: { songFolder: SongFolder; onDone: () => void }) {
  const { save } = useSongFolderChanges();
  return (
    <SongFolderForm
      songFolder={songFolder}
      name="Save"
      isBusy={save.isPending}
      error={save.error}
      onSubmit={(values) => save.mutate({ path: songFolder.path, ...values }, { onSuccess: onDone })}
    />
  );
}
