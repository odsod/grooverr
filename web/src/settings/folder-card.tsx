import { timestampDate } from "@bufbuild/protobuf/wkt";
import { FolderIcon, LoaderCircleIcon, RefreshCwIcon, Trash2Icon } from "lucide-react";

import { counted } from "@/components/counted";
import { Button } from "@/components/ui/button";
import type { Folder } from "@/gen/api/grooverr/v1/folder_pb";
import { isBusy } from "@/settings/use-folders";

type FolderCardProps = {
  folder: Folder;
  onRefresh: () => void;
  /** Not set for a role that cannot. */
  onRemove: (() => void) | undefined;
};

/** One folder of the library: how much is in it, and what a person must correct. */
export function FolderCard({ folder, onRefresh, onRemove }: FolderCardProps) {
  const { directory, packCount, songCount, pendingSongCount, refreshTime, freeBytes, writable, problems } = folder;
  const busy = isBusy(folder);
  const facts = [
    counted(packCount, "pack"),
    counted(songCount, "song"),
    freeBytes > 0n && `${Math.round(Number(freeBytes) / 1e9)} GB free`,
  ];
  return (
    <li className="grid gap-2 rounded-lg border bg-card p-3 text-card-foreground">
      <div className="flex items-start gap-3">
        <FolderIcon className="mt-0.5 size-5 shrink-0 text-muted-foreground" />
        <div className="min-w-0 flex-1">
          <h2 className="font-medium wrap-anywhere">{directory}</h2>
          <p className="text-muted-foreground tabular-nums">{facts.filter(Boolean).join(" · ")}</p>
        </div>
        <Button
          variant="outline"
          size="icon"
          aria-label={`Look for changes in ${directory}`}
          title="Look for changes"
          disabled={busy}
          onClick={onRefresh}
        >
          <RefreshCwIcon />
        </Button>
        <Button
          variant="outline"
          size="icon"
          aria-label={`Remove ${directory}`}
          title={onRemove ? "Remove from the library" : "Only an Admin can remove a folder"}
          disabled={!onRemove}
          onClick={onRemove}
        >
          <Trash2Icon />
        </Button>
      </div>
      {busy && (
        <output className="flex items-center gap-2 text-primary tabular-nums">
          <LoaderCircleIcon className="size-4 animate-spin" />
          {pendingSongCount > 0 ? `${counted(pendingSongCount, "song")} left to read` : "Looking for changes"}
        </output>
      )}
      {problems.map(({ message }) => (
        <p key={message} role="alert" className="wrap-anywhere text-destructive">
          {message}
        </p>
      ))}
      {/* Not known before it was read once. */}
      {refreshTime && !writable && (
        <p className="text-muted-foreground">
          Grooverr can only read here, so it puts no downloads in this folder and corrects no songs.
        </p>
      )}
      {refreshTime && !busy && (
        <p className="text-xs text-muted-foreground tabular-nums">
          Last read {timestampDate(refreshTime).toLocaleString("sv", { dateStyle: "short", timeStyle: "short" })}
        </p>
      )}
    </li>
  );
}
