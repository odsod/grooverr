import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { Link } from "@tanstack/react-router";
import { FolderIcon, LoaderCircleIcon, RefreshCwIcon } from "lucide-react";
import { Fragment, useState } from "react";

import { counted } from "@/components/counted";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { sizeText } from "@/discover/format";
import { type SongFolder, SongFolderSchema } from "@/gen/api/grooverr/v1/song_folder_pb";
import { type FolderActions, FolderCard } from "@/settings/folder-card";
import { SongFolderForm } from "@/settings/song-folder-form";
import { isBusy, useSongFolderChanges } from "@/settings/use-song-folders";

type SongFolderCardProps = {
  songFolder: SongFolder;
  onRefresh: () => void;
  /** Not set for who cannot change it. */
  actions: FolderActions | undefined;
};

/** A directory with packs: how much is in it, and what a person must correct. */
export function SongFolderCard({ songFolder, onRefresh, actions }: SongFolderCardProps) {
  const { displayName, directory, packCount, songCount, pendingSongCount } = songFolder;
  const { refreshTime, freeBytes, sizeBytes, writable, problems } = songFolder;
  const busy = isBusy(songFolder);
  const { field } = SongFolderSchema;
  const [isEditing, setIsEditing] = useState(false);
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
    // Not known before it was read once.
    refreshTime && !writable && "Read-only",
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
      actions={actions}
      onEdit={() => setIsEditing(true)}
      question="Its packs are then not in the library any more."
      button={
        <Button
          variant="ghost"
          size="icon"
          aria-label="Look for changes"
          title="Look for changes"
          disabled={busy}
          onClick={onRefresh}
        >
          <RefreshCwIcon />
        </Button>
      }
    >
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
      <Dialog open={isEditing} onOpenChange={setIsEditing}>
        <DialogContent title={`Edit ${displayName}`}>
          <EditSongFolder songFolder={songFolder} onDone={() => setIsEditing(false)} />
        </DialogContent>
      </Dialog>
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
