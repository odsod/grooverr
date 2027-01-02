import { useHotkey } from "@tanstack/react-hotkeys";
import { createFileRoute, Link } from "@tanstack/react-router";
import { cn } from "cn";
import { RefreshCwIcon, SlidersHorizontalIcon, XIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { DelayedInput } from "@/components/ui/delayed-input";
import { DownloadProgress } from "@/discover/download-progress";
import { DownloadTo } from "@/discover/download-to";
import { InLibrary } from "@/discover/get-button";
import type { Opened } from "@/discover/publication-list";
import { Results } from "@/discover/results";
import { type DiscoverSearch, isLink, readDiscoverSearch } from "@/discover/search";
import { SongDetails } from "@/discover/song-details";
import { Reading, Unreachable } from "@/discover/unreachable";
import { useCatalogue, useCatalogueWatch } from "@/discover/use-catalogue";
import { useDownloads, useGet, useSending, type Wanted } from "@/discover/use-downloads";
import { Download_State } from "@/gen/api/grooverr/v1/download_pb";
import { useCanGet, useTakesNoDownloads } from "@/playlists/use-can-change";
import { useLookAgain, useSites } from "@/settings/use-sites";
import { shortcuts } from "@/shortcuts";

export const Route = createFileRoute("/_app/discover")({ validateSearch: readDiscoverSearch, component: Discover });

/** What there is on all sites, and how to get it. */
function Discover() {
  const search = Route.useSearch();
  const { q, song } = search;
  const navigate = Route.useNavigate();
  // `replace`, so that the back button goes to the last list, and not through each filter and song.
  const change = (next: DiscoverSearch) => void navigate({ search: (now) => ({ ...now, ...next }), replace: true });
  // What was open can be missing in another list.
  const changeList = (next: DiscoverSearch) => change({ ...next, pack: undefined, song: undefined });
  const searchRef = useRef<HTMLInputElement>(null);
  useHotkey(shortcuts.search, () => searchRef.current?.focus());
  // The field keeps its own text, and a search also ends by a link or the back button.
  useEffect(() => {
    if (searchRef.current && searchRef.current !== document.activeElement) searchRef.current.value = q ?? "";
  }, [q]);

  const { data: sites = [], isSuccess, isPending, error: sitesError } = useSites();
  const allOff = isSuccess && sites.every(({ enabled }) => !enabled);
  const { lookAgain, isLooking, error: lookError } = useLookAgain();
  const { isEmpty, isReading, reading, down } = useCatalogue();
  const [hasFilterArea, setHasFilterArea] = useState(false);
  useCatalogueWatch();
  const canGet = useCanGet();
  const takesNone = useTakesNoDownloads();
  const get = useGet();
  const sending = useSending();
  const onGet = (wanted: Wanted) => get.mutate(wanted);
  useDroppedFiles((file) => canGet && onGet({ file }));
  const opened: Opened = {
    pack: search.pack,
    onPack: (next) => change({ pack: next, song: undefined }),
    song,
    onSong: (next) => change({ song: next }),
    onGet,
  };
  return (
    <Page
      title="Discover"
      tools={
        <>
          <div className="ml-auto flex gap-1 md:order-last md:ml-0 md:gap-2">
            <Button
              variant="ghost"
              size="icon"
              className="text-muted-foreground"
              aria-label="Look again"
              title="Read the sites again. Grooverr does it by itself once a day."
              disabled={allOff || isLooking}
              onClick={lookAgain}
            >
              <RefreshCwIcon className={cn((isLooking || reading.length > 0) && "animate-spin")} />
            </Button>
          </div>
          <search className="flex w-full gap-2 md:w-auto md:flex-1">
            <DelayedInput
              ref={searchRef}
              type="search"
              aria-label="Search all sites"
              placeholder="Search all sites, or paste a link"
              defaultValue={q ?? ""}
              onChange={(next) => changeList({ q: next.trim() || undefined })}
              className="min-w-0 flex-1"
            />
            <Button
              variant="outline"
              aria-expanded={hasFilterArea}
              onClick={() => setHasFilterArea(!hasFilterArea)}
              className="aria-expanded:border-primary aria-expanded:bg-accent"
            >
              <SlidersHorizontalIcon />
              Filters
            </Button>
            {q !== undefined && (
              <Button
                variant="outline"
                size="icon"
                aria-label="Close the search"
                onClick={() => {
                  if (searchRef.current) searchRef.current.value = "";
                  changeList({ q: undefined, show: undefined });
                }}
              >
                <XIcon />
              </Button>
            )}
          </search>
        </>
      }
      details={song && <SongDetails path={song} onGet={onGet} onClose={() => change({ song: undefined })} />}
    >
      {!canGet && (
        <p className="text-muted-foreground">
          {takesNone
            ? "Grooverr has no song folder that it can write in. So each pack has a link to its site."
            : "You can look around. Only an Editor can get something."}
        </p>
      )}
      {canGet && <DownloadTo />}
      {lookError && <ErrorNotice error={lookError} />}
      {get.error && <ErrorNotice error={get.error} />}
      {sending.length > 0 && (
        <output className="animate-pulse text-muted-foreground">Sending {sending.join(", ")}…</output>
      )}
      {q !== undefined && isLink(q) && <LinkOffer url={q} canGet={canGet} onGet={onGet} />}
      {(q === undefined || !isLink(q)) && (
        <>
          <Reading sites={reading} />
          <Unreachable sites={down} />
          {sitesError && <ErrorNotice error={sitesError} />}
          {allOff && <AllOff />}
          {!allOff && isEmpty && isReading && (
            <Notice title="Grooverr reads the sites now">
              This is the first time, so it can take some minutes. The packs show here by themselves.
            </Notice>
          )}
          {/* The usual order depends on which of them are on. */}
          {isPending && <Loading />}
          {!allOff && !(isEmpty && isReading) && !isPending && (
            <Results
              search={search}
              off={sites.filter(({ enabled }) => !enabled).map(({ path }) => path)}
              opened={opened}
              hasFilterArea={hasFilterArea}
              onChange={changeList}
            />
          )}
        </>
      )}
    </Page>
  );
}

function AllOff() {
  return (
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
  );
}

type LinkOfferProps = { url: string; canGet: boolean; onGet: (wanted: Wanted) => void };

function LinkOffer({ url, canGet, onGet }: LinkOfferProps) {
  const { data: downloads = [] } = useDownloads();
  const download = downloads.find(({ content }) => content.case === "url" && content.value === url);
  const isDone = download?.state === Download_State.SUCCEEDED;
  const [pack] = download?.packs ?? [];
  return (
    <Notice
      title="Get what is at this link"
      action={
        isDone && pack !== undefined ? (
          <InLibrary name={download.displayName} pack={pack} song={download.song || undefined} />
        ) : download && !isDone ? (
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

/** Takes each file that somebody drops anywhere on the page. */
function useDroppedFiles(onFile: (file: File) => void) {
  const listener = useRef(onFile);
  useEffect(() => {
    listener.current = onFile;
  });
  useEffect(() => {
    // Without this, the browser opens the file.
    const allow = (event: DragEvent) => event.preventDefault();
    const drop = (event: DragEvent) => {
      event.preventDefault();
      for (const file of event.dataTransfer?.files ?? []) listener.current(file);
    };
    window.addEventListener("dragover", allow);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", allow);
      window.removeEventListener("drop", drop);
    };
  }, []);
}
