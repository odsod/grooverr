import { ChevronDownIcon, CircleAlertIcon } from "lucide-react";

import { describeError } from "@/api/errors";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { siteOf, sizeText } from "@/discover/format";
import { useRelease, useSiteNames } from "@/discover/use-catalogue";
import { useRetry, type Wanted } from "@/discover/use-downloads";
import { type Download, Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";
import type { Site } from "@/gen/api/grooverr/v1/site_pb";
import { useIsEditor } from "@/playlists/use-can-change";
import { isInTrouble } from "@/settings/site-words";
import { useSites } from "@/settings/use-sites";

const WORDS: Record<Download_State, string> = {
  [Download_State.STATE_UNSPECIFIED]: "",
  [Download_State.PENDING]: "Waiting",
  [Download_State.DOWNLOADING]: "",
  [Download_State.IMPORTING]: "Unpacking",
  [Download_State.SUCCEEDED]: "Done",
  [Download_State.FAILED]: "Failed",
};

type DownloadProgressProps = {
  download: Download;
  /** All releases of the same thing, and how to get one, if the page knows them. */
  releases?: string[];
  onGet?: ((wanted: Wanted) => void) | undefined;
};

/** How much has come, or a way to try again. */
export function DownloadProgress({ download, releases = [], onGet }: DownloadProgressProps) {
  const retry = useRetry();
  const canGet = useIsEditor();
  const { path, displayName, state, problems, downloadedBytes, sizeBytes } = download;
  const release = download.content.case === "release" ? download.content.value : "";
  const site = useSites().data?.find((each) => each.path === siteOf(release));
  const isBlocked = problems.some(({ reason }) => reason === Problem_Reason.SITE_BLOCKED);
  // Later the site can answer again, and then it is worth another try.
  if (state === Download_State.FAILED && isBlocked && site && isInTrouble(site))
    return <OtherWays download={download} site={site} releases={releases} onGet={canGet ? onGet : undefined} />;
  if (state === Download_State.FAILED && canGet) {
    const button = (
      <Button
        variant="outline"
        className="w-32 shrink-0 border-destructive px-2"
        title={problems.map(({ message }) => message).join(" ")}
        aria-label={`Try ${displayName} again`}
        disabled={retry.isPending}
        onClick={() => retry.mutate(path)}
      >
        <CircleAlertIcon className="text-destructive" />
        Try again
      </Button>
    );
    if (!retry.error) return button;
    return (
      <span className="grid w-32 shrink-0 gap-1">
        {button}
        <span role="alert" className="text-xs wrap-anywhere text-destructive">
          {describeError(retry.error).detail}
        </span>
      </span>
    );
  }
  // Who cannot try it again only sees how it went.
  if (state === Download_State.FAILED)
    return <span className="w-32 shrink-0 text-center font-display text-destructive">{WORDS[state]}</span>;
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

/** To try a site again that blocks programs is no use today. Another site can have it, and a person can get it there. Its page is only known if Grooverr has read it before. */
function OtherWays({ download, site, releases = [], onGet }: DownloadProgressProps & { site: Site }) {
  const nameOf = useSiteNames();
  const { data } = useRelease(download.content.case === "release" ? download.content.value : undefined);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="outline"
          className="w-32 shrink-0 border-destructive px-2"
          title={download.problems.map(({ message }) => message).join(" ")}
          aria-label={`${site.displayName} blocks programs. Other ways to get ${download.displayName}`}
        >
          <CircleAlertIcon className="text-destructive" />
          Blocked
          <ChevronDownIcon />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {onGet &&
          releases
            .filter((release) => siteOf(release) !== site.path)
            .map((release) => (
              <DropdownMenuItem key={release} onSelect={() => onGet({ release })}>
                Get from {nameOf(siteOf(release))}
              </DropdownMenuItem>
            ))}
        <DropdownMenuItem asChild>
          <a href={data?.pageUrl || site.pageUrl} target="_blank" rel="noreferrer">
            Open {data?.pageUrl && "its page on "}
            {site.displayName}
          </a>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
