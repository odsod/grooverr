import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { Link } from "@tanstack/react-router";
import { FolderIcon, LoaderCircleIcon, RefreshCwIcon } from "lucide-react";
import { Fragment } from "react";

import { counted } from "@/components/counted";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { sizeText } from "@/discover/format";
import { type Library, LibrarySchema } from "@/gen/api/grooverr/v1/library_pb";
import { isBusy } from "@/settings/use-library-state";

type LibraryCardProps = {
  library: Library;
  onRefresh: () => void;
  /** Turns the check of the sync on or off. Not set for a person who cannot. */
  onSyncCheck: ((isOn: boolean) => void) | undefined;
};

/** The folder of the library: how much is in it, and what a person must correct. */
export function LibraryCard({ library, onRefresh, onSyncCheck }: LibraryCardProps) {
  const { directory, packCount, songCount, pendingSongCount, refreshTime, freeBytes, sizeBytes, writable, problems } =
    library;
  const busy = isBusy(library);
  const { field } = LibrarySchema;
  const facts = [
    counted(packCount, "pack"),
    counted(songCount, "song"),
    isFieldSet(library, field.sizeBytes) && (
      <Link
        to="/library"
        search={{ show: "packs", sort: "-size_bytes" }}
        title="The largest packs"
        className="rounded-sm text-primary outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
      >
        {sizeText(sizeBytes)}
      </Link>
    ),
    isFieldSet(library, field.freeBytes) && `${sizeText(freeBytes)} free`,
  ].filter(Boolean);
  return (
    <section aria-label="Library" className="grid gap-2 rounded-lg border bg-card p-3 text-card-foreground">
      <div className="flex items-start gap-3">
        <FolderIcon className="mt-0.5 size-5 shrink-0 text-muted-foreground" />
        <div className="min-w-0 flex-1">
          <h2 className="font-medium wrap-anywhere">{directory}</h2>
          <p className="text-muted-foreground tabular-nums">
            {facts.map((fact, index) => (
              <Fragment key={index}>
                {index > 0 && " · "}
                {fact}
              </Fragment>
            ))}
          </p>
        </div>
        <Button
          variant="outline"
          size="icon"
          aria-label="Look for changes"
          title="Look for changes"
          disabled={busy}
          onClick={onRefresh}
        >
          <RefreshCwIcon />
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
          Grooverr can only read here, so it takes no downloads and corrects no songs.
        </p>
      )}
      {refreshTime && !busy && (
        <p className="text-xs text-muted-foreground tabular-nums">
          Last read {timestampDate(refreshTime).toLocaleString("sv", { dateStyle: "short", timeStyle: "short" })}
        </p>
      )}
      <div className="flex items-center gap-3 border-t pt-2">
        <div className="min-w-0 flex-1">
          <h3 id="sync-check" className="font-medium">
            Check if songs are in sync
          </h3>
          <p className="text-muted-foreground">
            {library.syncMeasurementEnabled
              ? "Listens to the music of each song once, in the background. Changes no files."
              : "Off. What was found before stays."}
          </p>
        </div>
        <Switch
          aria-labelledby="sync-check"
          checked={library.syncMeasurementEnabled}
          disabled={!onSyncCheck}
          onCheckedChange={onSyncCheck}
        />
      </div>
    </section>
  );
}
