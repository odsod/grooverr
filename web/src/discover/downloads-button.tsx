import { DownloadIcon, XIcon } from "lucide-react";
import { useState } from "react";

import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { DownloadProgress } from "@/discover/download-progress";
import { InLibrary } from "@/discover/get-button";
import { isAtWork, useClear, useDownloads, type Wanted } from "@/discover/use-downloads";
import { type Download, Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { useCanChange } from "@/playlists/use-can-change";

type DownloadsButtonProps = { onGet: (wanted: Wanted) => void; isSending: boolean };

/** How many are on their way. It opens the list, with what went wrong, and takes a file. */
export function DownloadsButton({ onGet, isSending }: DownloadsButtonProps) {
  const [isOpen, setIsOpen] = useState(false);
  const { data: downloads = [], error } = useDownloads();
  const clear = useClear();
  const canGet = useCanChange()("");
  const working = downloads.filter(isAtWork).length;
  const failed = downloads.filter(({ state }) => state === Download_State.FAILED).length;
  const problem = clear.error ?? error;
  return (
    <>
      <Button
        variant={failed + working > 0 ? "outline" : "ghost"}
        className={failed > 0 ? "border-destructive" : working > 0 ? "border-primary" : "text-muted-foreground"}
        aria-label={["Downloads", working > 0 && `${working} at work`, failed > 0 && `${failed} failed`]
          .filter(Boolean)
          .join(", ")}
        onClick={() => setIsOpen(true)}
      >
        <DownloadIcon />
        <span className="hidden sm:inline">Downloads</span>
        {working > 0 && <span className="tabular-nums">{working}</span>}
        {failed > 0 && <span className="text-destructive tabular-nums">{failed} failed</span>}
      </Button>
      <Dialog open={isOpen} onOpenChange={setIsOpen}>
        <DialogContent title="Downloads">
          {problem && <ErrorNotice error={problem} />}
          {downloads.length === 0 && (
            <p className="text-muted-foreground">Nothing yet. Press “Get” on a pack or a song.</p>
          )}
          <ul aria-label="Downloads" className="max-h-[50dvh] overflow-y-auto">
            {downloads.map((download) => (
              <DownloadLine
                key={download.path}
                download={download}
                onClear={canGet ? () => clear.mutate(download.path) : undefined}
              />
            ))}
          </ul>
          {canGet && (
            <label className="grid gap-1.5 text-sm text-muted-foreground">
              {isSending
                ? "Sending the file…"
                : "Do you have a zip file with songs? Drop it on the page, or choose it here."}
              <input
                type="file"
                accept=".zip"
                disabled={isSending}
                onChange={({ target }) => {
                  const file = target.files?.[0];
                  if (file) onGet({ file });
                  target.value = "";
                }}
                className="w-full text-foreground file:mr-3 file:h-9 file:cursor-pointer file:rounded-md file:border file:border-solid file:border-input file:bg-card file:px-4 file:font-display file:text-base"
              />
            </label>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}

function DownloadLine({ download, onClear }: { download: Download; onClear: (() => void) | undefined }) {
  const { displayName, problems, state, packs, song } = download;
  const [pack] = packs;
  return (
    <li className="flex items-center gap-2 border-b py-2">
      <span className="min-w-0 flex-1">
        <span className="block truncate font-medium">{displayName}</span>
        {problems.map(({ message }) => (
          <span key={message} className="block text-sm wrap-anywhere text-destructive">
            {message}
          </span>
        ))}
      </span>
      {state === Download_State.SUCCEEDED ? (
        pack === undefined ? (
          <span className="text-muted-foreground">Not in the library any more</span>
        ) : (
          <InLibrary name={displayName} pack={pack} song={song || undefined} />
        )
      ) : (
        <DownloadProgress download={download} />
      )}
      {onClear && (
        <Button
          variant="ghost"
          size="icon"
          aria-label={`${isAtWork(download) ? "Stop" : "Clear"} ${displayName}`}
          onClick={onClear}
        >
          <XIcon />
        </Button>
      )}
    </li>
  );
}
