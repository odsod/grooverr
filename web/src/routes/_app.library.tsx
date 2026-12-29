import { useHotkey } from "@tanstack/react-hotkeys";
import { createFileRoute, Link } from "@tanstack/react-router";
import {
  ArrowDownWideNarrowIcon,
  ChevronsDownUpIcon,
  ChevronsUpDownIcon,
  SlidersHorizontalIcon,
  XIcon,
} from "lucide-react";
import { useEffect, useRef } from "react";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { useClosed } from "@/components/fold";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { DelayedInput } from "@/components/ui/delayed-input";
import { PackTree } from "@/library/pack-tree";
import { isSearch, type LibrarySearch, readLibrarySearch } from "@/library/search";
import { SearchResults } from "@/library/search-results";
import { ofStyle, useLibrary } from "@/library/use-library";
import { useCanChange } from "@/playlists/use-can-change";
import { shortcuts } from "@/shortcuts";
import { PlayStyleSwitch, usePlayStyle } from "@/songs/play-style";

export const Route = createFileRoute("/_app/library")({ validateSearch: readLibrarySearch, component: Library });

/** From series to pack to song, all in one list. A search shows what it finds instead, by type. */
function Library() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  // `replace`, so that the back button leaves the page and does not go through each song.
  const change = (next: LibrarySearch) => void navigate({ search: (now) => ({ ...now, ...next }), replace: true });
  const { data: library, error, refetch } = useLibrary();
  const { name, stepsType } = usePlayStyle();
  const groups = library && ofStyle(library, stepsType);
  const canOrder = useCanChange()("") && library?.some(({ path }) => path !== "");
  const { closed, close, toggle } = useClosed("closed-series");

  const isSearching = isSearch(search);
  const searchRef = useRef<HTMLInputElement>(null);
  useHotkey(shortcuts.search, () => searchRef.current?.focus());
  // The field keeps its own text, and a search also ends by a press on the logo.
  useEffect(() => {
    if (!isSearching && searchRef.current) searchRef.current.value = "";
  }, [isSearching]);

  const count = groups?.reduce((sum, { packs }) => sum + packs.length, 0) ?? 0;
  const foldName = closed.length > 0 ? "Open all series" : "Close all series";
  return (
    <Page
      title="Library"
      note={groups && counted(count, "pack")}
      tools={
        <>
          <PlayStyleSwitch />
          <search className="flex w-full gap-2 md:w-auto md:flex-1">
            <DelayedInput
              ref={searchRef}
              type="search"
              aria-label="Search the library"
              placeholder="Pack, song, artist or step artist"
              defaultValue={search.q ?? ""}
              // Without words, a search that is open stays open.
              onChange={(q) => change({ q: q.trim() || undefined, show: search.show ?? "all", chart: undefined })}
              className="min-w-0 flex-1"
            />
            {isSearching ? (
              <Button
                variant="outline"
                onClick={() =>
                  void navigate({ search: search.pack === undefined ? {} : { pack: search.pack }, replace: true })
                }
              >
                <XIcon />
                Close
              </Button>
            ) : (
              <>
                <Button variant="outline" onClick={() => change({ show: "all", chart: undefined })}>
                  <SlidersHorizontalIcon />
                  Filters
                </Button>
                <Button
                  variant="outline"
                  size="icon"
                  aria-label={foldName}
                  title={foldName}
                  onClick={() => close(closed.length > 0 ? [] : (groups ?? []).map((group) => group.path))}
                >
                  {closed.length > 0 ? <ChevronsUpDownIcon /> : <ChevronsDownUpIcon />}
                </Button>
                {canOrder && (
                  <Button asChild variant="outline" size="icon">
                    <Link to="/library/order" aria-label="Order series" title="Order series">
                      <ArrowDownWideNarrowIcon />
                    </Link>
                  </Button>
                )}
              </>
            )}
          </search>
        </>
      }
      details={search.chart && <OpenChart path={search.chart} onOpen={(chart) => change({ chart })} />}
    >
      {error && (
        <ErrorNotice
          error={error}
          action={
            <Button variant="outline" onClick={() => void refetch()}>
              Try again
            </Button>
          }
        />
      )}
      {!groups && !error && <Loading />}
      {library?.length === 0 && (
        <Notice title="No packs">
          The library has no packs yet.{" "}
          <Link to="/settings/library" className="underline">
            See where it looks.
          </Link>
        </Notice>
      )}
      {library && library.length > 0 && count === 0 && (
        <Notice title={`No packs with ${name.toLowerCase()}`}>Choose the other style above.</Notice>
      )}
      {groups && count > 0 && isSearching && <SearchResults groups={groups} search={search} onChange={change} />}
      {groups && count > 0 && !isSearching && (
        <PackTree groups={groups} closed={closed} onToggle={toggle} open={search} onChange={change} />
      )}
    </Page>
  );
}
