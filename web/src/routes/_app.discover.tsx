import { useHotkey } from "@tanstack/react-hotkeys";
import { createFileRoute, Link } from "@tanstack/react-router";
import { cn } from "cn";
import { GlobeIcon, RefreshCwIcon, XIcon } from "lucide-react";
import { useEffect, useRef } from "react";

import { ErrorNotice, Notice } from "@/components/notice";
import { Page } from "@/components/page";
import { QuietChoice } from "@/components/quiet-choice";
import { Button } from "@/components/ui/button";
import { DelayedInput } from "@/components/ui/delayed-input";
import { DownloadProgress } from "@/discover/download-progress";
import { DownloadsButton } from "@/discover/downloads-button";
import { FoundOffers } from "@/discover/found-offers";
import { NewPacks } from "@/discover/new-packs";
import { ReleaseDetails } from "@/discover/release-details";
import type { Opened } from "@/discover/release-rows";
import { type DiscoverSearch, isLink, readDiscoverSearch } from "@/discover/search";
import { useDownloads, useGet, type Wanted } from "@/discover/use-downloads";
import { useCanChange } from "@/playlists/use-can-change";
import { useLookAgain, useSites } from "@/settings/use-sites";
import { shortcuts } from "@/shortcuts";

export const Route = createFileRoute("/_app/discover")({ validateSearch: readDiscoverSearch, component: Discover });

/** As the library, but for what it does not have. */
function Discover() {
  const { q, show = "all", site, list, ranking, pack, from, song } = Route.useSearch();
  const navigate = Route.useNavigate();
  const change = (next: DiscoverSearch) => void navigate({ search: (now) => ({ ...now, ...next }), replace: true });
  const searchRef = useRef<HTMLInputElement>(null);
  useHotkey(shortcuts.search, () => searchRef.current?.focus());
  const isDefault = q === undefined && list === undefined && site === undefined;
  // The field keeps its own text, and a search also ends by a press on the place.
  useEffect(() => {
    if (q === undefined && searchRef.current) searchRef.current.value = "";
  }, [q]);

  const { data: sites = [], isSuccess } = useSites();
  const allOff = isSuccess && sites.every(({ enabled }) => !enabled);
  const withFiles = sites.filter(({ enabled, hasReleases }) => enabled && hasReleases);
  const { lookAgain, isLooking, error: lookError } = useLookAgain();
  const canGet = useCanChange()("");
  const get = useGet();
  const onGet = (wanted: Wanted) => get.mutate(wanted);
  useDroppedFile((file) => canGet && onGet({ file }));
  const opened: Opened = {
    pack,
    onPack: (next) => change({ pack: next, song: undefined }),
    song,
    onSong: (next) => change({ song: next }),
    onGet,
  };
  return (
    <Page
      title="Discover"
      tools={
        <search className="flex w-full flex-wrap gap-2 md:w-auto md:flex-1 md:flex-nowrap">
          <DelayedInput
            ref={searchRef}
            type="search"
            aria-label="Search all sites"
            placeholder="Search all sites, or paste a link"
            defaultValue={q ?? ""}
            onChange={(next) =>
              change({ q: next.trim() || undefined, list: undefined, pack: undefined, song: undefined })
            }
            className="min-w-full flex-1 md:min-w-0"
          />
          {withFiles.length > 1 && (
            <QuietChoice
              icon={<GlobeIcon />}
              all="All sites"
              options={withFiles.map(({ path, displayName }) => ({ value: path, name: displayName }))}
              value={site}
              // What is open can be of another site.
              onChange={(next) => change({ site: next, list: undefined, pack: undefined, song: undefined })}
            />
          )}
          <DownloadsButton onGet={onGet} isSending={get.isPending && "file" in get.variables} />
          <Button
            variant="ghost"
            className="text-muted-foreground"
            aria-label="Look again"
            title="Ask the sites again. Grooverr does it by itself after a day."
            disabled={allOff || isLooking}
            onClick={lookAgain}
          >
            <RefreshCwIcon className={cn(isLooking && "animate-spin")} />
            <span className="hidden lg:inline">Look again</span>
          </Button>
          {!isDefault && (
            <Button variant="outline" onClick={() => void navigate({ search: {}, replace: true })}>
              <XIcon />
              Close
            </Button>
          )}
        </search>
      }
      details={
        song && <ReleaseDetails key={song} path={song} onGet={onGet} onClose={() => change({ song: undefined })} />
      }
    >
      {!canGet && <p className="text-muted-foreground">You can look around. Only an Editor can get something.</p>}
      {lookError && <ErrorNotice error={lookError} />}
      {get.error && <ErrorNotice error={get.error} />}
      {q !== undefined && isLink(q) && <LinkOffer url={q} canGet={canGet} onGet={onGet} />}
      {q !== undefined && !isLink(q) && (
        <FoundOffers q={q} site={site} show={show} onShow={(next) => change({ show: next })} {...opened} />
      )}
      {q === undefined && allOff && (
        <Notice
          title="All sites are off"
          action={
            <Button asChild variant="outline">
              <Link to="/settings/sites">Sites</Link>
            </Button>
          }
        >
          Turn one on to see what it has. A link or a zip file works also without them.
        </Notice>
      )}
      {q === undefined && !allOff && (
        <NewPacks
          {...opened}
          site={site}
          list={list}
          onList={(next) => change({ list: next, pack: undefined })}
          ranking={ranking}
          onRanking={(next) => change({ ranking: next, pack: undefined, song: undefined })}
          from={from}
          onPack={(next, id) => change({ pack: next, from: id, song: undefined })}
        />
      )}
    </Page>
  );
}

type LinkOfferProps = { url: string; canGet: boolean; onGet: (wanted: Wanted) => void };

function LinkOffer({ url, canGet, onGet }: LinkOfferProps) {
  const { data: downloads = [] } = useDownloads();
  const download = downloads.find(({ content }) => content.case === "url" && content.value === url);
  return (
    <Notice
      title="Get what is at this link"
      action={
        download ? (
          <DownloadProgress download={download} />
        ) : (
          <Button disabled={!canGet} onClick={() => onGet({ url })}>
            Get
          </Button>
        )
      }
    >
      {url}
      <br />
      It must be a zip file with packs or songs.
    </Notice>
  );
}

/** Takes a file that somebody drops anywhere on the page. */
function useDroppedFile(onFile: (file: File) => void) {
  const listener = useRef(onFile);
  useEffect(() => {
    listener.current = onFile;
  });
  useEffect(() => {
    // Without this, the browser opens the file.
    const allow = (event: DragEvent) => event.preventDefault();
    const drop = (event: DragEvent) => {
      event.preventDefault();
      const file = event.dataTransfer?.files[0];
      if (file) listener.current(file);
    };
    window.addEventListener("dragover", allow);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", allow);
      window.removeEventListener("drop", drop);
    };
  }, []);
}
