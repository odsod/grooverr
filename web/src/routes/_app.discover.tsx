import { useHotkey } from "@tanstack/react-hotkeys";
import { createFileRoute, Link } from "@tanstack/react-router";
import { cn } from "cn";
import { ArrowLeftIcon, GlobeIcon, RefreshCwIcon, XIcon } from "lucide-react";
import { useEffect, useRef } from "react";

import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { QuietChoice } from "@/components/quiet-choice";
import { Segments } from "@/components/segments";
import { Button } from "@/components/ui/button";
import { DelayedInput } from "@/components/ui/delayed-input";
import { DownloadProgress } from "@/discover/download-progress";
import { DownloadsButton } from "@/discover/downloads-button";
import { EventPacks, EventsView } from "@/discover/events-view";
import { Found } from "@/discover/found";
import { PacksView } from "@/discover/packs-view";
import type { Opened } from "@/discover/publication-list";
import { type DiscoverSearch, isLink, readDiscoverSearch, usualOrder, type View } from "@/discover/search";
import { SongDetails } from "@/discover/song-details";
import { SongsView } from "@/discover/songs-view";
import { StepArtistPacks, StepArtistsView } from "@/discover/step-artists-view";
import { Reading, Unreachable } from "@/discover/unreachable";
import { useCatalogue, useCatalogueWatch, useRankings } from "@/discover/use-catalogue";
import { useDownloads, useGet, type Wanted } from "@/discover/use-downloads";
import { Indexer_Provides } from "@/gen/api/grooverr/v1/indexer_pb";
import { RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import { useCanChange } from "@/playlists/use-can-change";
import { useLookAgain, useSites } from "@/settings/use-sites";
import { shortcuts } from "@/shortcuts";

export const Route = createFileRoute("/_app/discover")({ validateSearch: readDiscoverSearch, component: Discover });

const VIEWS: { value: View; name: string }[] = [
  { value: "packs", name: "Packs" },
  { value: "songs", name: "Songs" },
  { value: "events", name: "Events" },
  { value: "artists", name: "Step artists" },
];

/** What there is on all sites, and how to get it. */
function Discover() {
  const search = Route.useSearch();
  const { q, view = "packs", site, song } = search;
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

  const { data: sites = [], isSuccess } = useSites();
  const allOff = isSuccess && sites.every(({ enabled }) => !enabled);
  const withFiles = sites.filter(({ enabled, provides }) => enabled && provides.includes(Indexer_Provides.RELEASES));
  const { lookAgain, isLooking, error: lookError } = useLookAgain();
  const { isEmpty, isReading, reading, down } = useCatalogue();
  useCatalogueWatch();
  const canGet = useCanChange()("");
  const get = useGet();
  const onGet = (wanted: Wanted) => get.mutate(wanted);
  useDroppedFile((file) => canGet && onGet({ file }));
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
            {withFiles.length > 1 && (
              <QuietChoice
                icon={<GlobeIcon />}
                all="All sites"
                options={withFiles.map(({ path, displayName }) => ({ value: path, name: displayName }))}
                value={site}
                onChange={(next) => changeList({ site: next })}
              />
            )}
            <DownloadsButton onGet={onGet} isSending={get.isPending && "file" in get.variables} />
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
          {q === undefined && (
            <Segments
              label="What to look at"
              options={VIEWS}
              value={view}
              onChange={(next) => void navigate({ search: { view: next, site } })}
            />
          )}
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
            {q !== undefined && (
              <Button
                variant="outline"
                onClick={() => {
                  if (searchRef.current) searchRef.current.value = "";
                  changeList({ q: undefined, show: undefined });
                }}
              >
                <XIcon />
                Close
              </Button>
            )}
          </search>
        </>
      }
      details={song && <SongDetails key={song} path={song} onGet={onGet} onClose={() => change({ song: undefined })} />}
    >
      {!canGet && <p className="text-muted-foreground">You can look around. Only an Editor can get something.</p>}
      {lookError && <ErrorNotice error={lookError} />}
      {get.error && <ErrorNotice error={get.error} />}
      {q !== undefined && isLink(q) && <LinkOffer url={q} canGet={canGet} onGet={onGet} />}
      {(q === undefined || !isLink(q)) && (
        <>
          <Reading sites={reading} />
          <Unreachable sites={down} />
          {allOff ? (
            <AllOff />
          ) : (
            <Shown search={search} opened={opened} isFirstTime={isEmpty && isReading} onChange={changeList} />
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

type ShownProps = {
  search: DiscoverSearch;
  opened: Opened;
  /** Grooverr reads the sites, and has no pack yet. */
  isFirstTime: boolean;
  onChange: (change: DiscoverSearch) => void;
};

/** What a search finds, what is open, or the list that somebody chose. */
function Shown({ search, opened, isFirstTime, onChange }: ShownProps) {
  const { q, show = "all", view = "packs", order, site, event, artist, name = "" } = search;
  const rankings = useRankings();
  if (isFirstTime)
    return (
      <Notice title="Grooverr reads the sites now">
        This is the first time, so it can take some minutes. The packs show here by themselves.
      </Notice>
    );
  if (q !== undefined)
    return <Found q={q} site={site} show={show} onShow={(next) => onChange({ show: next })} {...opened} />;
  if (view === "events") {
    if (event === undefined) return <EventsView />;
    return (
      <>
        <BackTo view="events" name="All events" />
        <EventPacks path={event} {...opened} />
      </>
    );
  }
  if (view === "artists" && artist !== undefined)
    return (
      <>
        <BackTo view="artists" name="All step artists" />
        <StepArtistPacks path={artist} {...opened} />
      </>
    );
  // The usual order is one of them.
  if (rankings.isPending) return <Loading />;
  const ofType = (type: RankingEntry_Type) =>
    (rankings.data?.results ?? []).filter(({ entryType }) => entryType === type);
  const onRanking = (next: string) => onChange({ order: next });
  return (
    <>
      {rankings.error && <ErrorNotice error={rankings.error} />}
      {view === "packs" && (
        <PacksView
          search={search}
          rankings={ofType(RankingEntry_Type.PACK)}
          order={order ?? usualOrder(ofType(RankingEntry_Type.PACK))}
          onChange={onChange}
          {...opened}
        />
      )}
      {view === "songs" && (
        <SongsView
          rankings={ofType(RankingEntry_Type.SONG)}
          ranking={order}
          site={site}
          onRanking={onRanking}
          opened={opened}
        />
      )}
      {view === "artists" && (
        <StepArtistsView
          rankings={ofType(RankingEntry_Type.STEP_ARTIST)}
          ranking={order}
          onRanking={onRanking}
          name={name}
          onName={(next) => onChange({ name: next })}
        />
      )}
    </>
  );
}

function BackTo({ view, name }: { view: View; name: string }) {
  return (
    <Button asChild variant="ghost" className="shrink-0 self-start px-2 text-muted-foreground">
      <Link to="/discover" search={{ view }}>
        <ArrowLeftIcon />
        {name}
      </Link>
    </Button>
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
