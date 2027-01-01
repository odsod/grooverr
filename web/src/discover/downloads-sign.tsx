import { DownloadIcon, XIcon } from "lucide-react";

import { ErrorNotice } from "@/components/notice";
import { Sign } from "@/components/sign";
import { Button } from "@/components/ui/button";
import { DownloadProgress } from "@/discover/download-progress";
import { InLibrary } from "@/discover/get-button";
import { isAtWork, useClear, useDownloads, useGet } from "@/discover/use-downloads";
import { type Download, Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { useCanChange } from "@/playlists/use-can-change";

/** How many are on their way, and how many failed. Its panel has the list, and takes a file. */
export function DownloadsSign() {
  const { data: downloads = [], error } = useDownloads();
  const clear = useClear();
  const send = useGet();
  const canGet = useCanChange()("");
  const working = downloads.filter(isAtWork).length;
  const failed = downloads.filter(({ state }) => state === Download_State.FAILED).length;
  const problem = send.error ?? clear.error ?? error;
  return (
    // Who cannot correct a failed one needs no red dot.
    <Sign name="Downloads" icon={DownloadIcon} working={working} wrong={canGet ? failed : 0} wrongWord="failed">
      {problem && <ErrorNotice error={problem} />}
      {downloads.length === 0 && (
        <p className="text-muted-foreground">Nothing yet. Press “Get” on a pack or a song in Discover.</p>
      )}
      <ul aria-label="Downloads" className="max-h-[40dvh] overflow-y-auto">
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
          {send.isPending
            ? "Sending the file…"
            : "Do you have a zip file with songs? Choose it here, or drop it on Discover."}
          <input
            type="file"
            accept=".zip"
            disabled={send.isPending}
            onChange={({ target }) => {
              const file = target.files?.[0];
              if (file) send.mutate({ file });
              target.value = "";
            }}
            className="w-full text-foreground file:mr-3 file:h-9 file:cursor-pointer file:rounded-md file:border file:border-solid file:border-input file:bg-card file:px-4 file:font-display file:text-base"
          />
        </label>
      )}
    </Sign>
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
