import { CircleAlertIcon } from "lucide-react";

import { Button } from "@/components/ui/button";
import { sizeText } from "@/discover/format";
import { useRetry } from "@/discover/use-downloads";
import { type Download, Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { useCanChange } from "@/playlists/use-can-change";

const WORDS: Record<Download_State, string> = {
  [Download_State.STATE_UNSPECIFIED]: "",
  [Download_State.PENDING]: "Waiting",
  [Download_State.DOWNLOADING]: "",
  [Download_State.IMPORTING]: "Unpacking",
  [Download_State.SUCCEEDED]: "Done",
  [Download_State.FAILED]: "Failed",
};

/** How much has come, or a way to try again. */
export function DownloadProgress({ download }: { download: Download }) {
  const retry = useRetry();
  const canGet = useCanChange()("");
  const { path, displayName, state, problems, downloadedBytes, sizeBytes } = download;
  if (state === Download_State.FAILED) {
    return (
      <Button
        variant="outline"
        className="w-32 shrink-0 border-destructive px-2"
        title={problems.map(({ message }) => message).join(" ")}
        aria-label={`Try ${displayName} again`}
        disabled={!canGet || retry.isPending}
        onClick={() => retry.mutate(path)}
      >
        <CircleAlertIcon className="text-destructive" />
        Try again
      </Button>
    );
  }
  // Some sites do not say how large a file is.
  const percent = sizeBytes > 0n ? Math.floor((Number(downloadedBytes) / Number(sizeBytes)) * 100) : undefined;
  const isComing = state === Download_State.DOWNLOADING;
  const filled = isComing ? (percent ?? 0) : state === Download_State.PENDING ? 0 : 100;
  return (
    <span className="relative inline-flex h-9 w-32 shrink-0 items-center justify-center overflow-hidden rounded-md border border-primary bg-card">
      <progress className="sr-only" aria-label={displayName} max={100} value={isComing ? percent : undefined} />
      <span aria-hidden className="absolute inset-y-0 left-0 bg-primary/30" style={{ width: `${filled}%` }} />
      <span className="relative font-display tabular-nums">
        {isComing ? (percent === undefined ? sizeText(downloadedBytes) : `${percent} %`) : WORDS[state]}
      </span>
    </span>
  );
}
