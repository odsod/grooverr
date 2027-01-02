import { useQuery } from "@connectrpc/connect-query";
import { keepPreviousData } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { CompassIcon } from "lucide-react";

import { useHearts } from "@/charts/use-hearts";
import { FEW, Few } from "@/components/few";
import { ErrorNotice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { ResultTabs } from "@/components/result-tabs";
import { Button } from "@/components/ui/button";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { ChartResults } from "@/library/chart-results";
import { NothingFits } from "@/library/nothing-fits";
import { PackList, PackTree } from "@/library/pack-tree";
import {
  chartFilter,
  findPacks,
  hasPackFilter,
  hasSongFilter,
  type LibrarySearch,
  songFilter,
  type SongSearch,
  isOnlyForSongs,
  packOrder,
  wordsFilter,
} from "@/library/search";
import { SearchFilters } from "@/library/search-filters";
import { SongResults } from "@/library/song-results";
import { useFoundSongs } from "@/library/use-found-songs";
import { type PackGroup, usePackPaths } from "@/library/use-library";
import { SelectSongs } from "@/selection/select-songs";
import { CLOSED } from "@/songs/open-search";
import { usePlayStyle } from "@/songs/play-style";
import { useSongList } from "@/songs/use-song-list";

type SearchResultsProps = {
  /** All packs of the chosen style. */
  groups: PackGroup[];
  search: LibrarySearch;
  onChange: (change: LibrarySearch) => void;
};

/** What a search finds, with a tab for each type. */
export function SearchResults({ groups, search: asked, onChange }: SearchResultsProps) {
  const { show = "all", q, event, tag, folder } = asked;
  const { stepsType } = usePlayStyle();
  const isOfPacks = hasPackFilter(asked);
  const { hearts, isLoading } = useHearts();
  // Without words and without a filter for packs, all fit. That says something only in their own tab.
  const isAll = q === undefined && !isOfPacks && !asked.heart;
  const ofWords = usePackPaths({ filter: wordsFilter(q) });
  const isWaiting = q !== undefined && ofWords.isPending;
  const hasNoPacks = (isAll && show !== "packs") || hasSongFilter(asked) || isWaiting;
  const found = hasNoPacks
    ? []
    : findPacks(groups, asked, { hearts, found: q === undefined ? undefined : ofWords.data });
  const search: SongSearch = {
    ...asked,
    packs: isOfPacks
      ? findPacks(groups, { event, tag, folder }).flatMap((group) => group.packs.map(({ path }) => path))
      : undefined,
  };
  const packs = bestFirst(
    found.flatMap((group) => group.packs),
    ofWords.data,
  );
  const songs = useFoundSongs(search, FEW);
  const charts = useQuery(
    ChartService.method.listCharts,
    { filter: chartFilter(search, stepsType), maxPageSize: 1 },
    { placeholderData: keepPreviousData },
  );
  const tabs = [
    { type: "all", name: "All", total: undefined },
    { type: "packs", name: "Packs", total: packs.length },
    { type: "songs", name: "Songs", total: songs.data?.pages[0]?.totalSize },
    ...(isOnlyForSongs(asked) ? [] : [{ type: "charts", name: "Charts", total: charts.data?.totalSize } as const]),
  ] as const;
  const isLoadingPacks = isWaiting || (asked.heart === true && isLoading);
  if (ofWords.error) return <ErrorNotice error={ofWords.error} />;
  return (
    <>
      <div className="flex flex-col gap-2 lg:flex-row lg:items-center lg:gap-6">
        <ResultTabs tabs={tabs} value={show} onChange={(type) => onChange({ show: type, sort: undefined })} />
        <SearchFilters
          packs={groups.flatMap((group) => group.packs)}
          search={asked}
          onChange={(next) => onChange({ ...next, ...CLOSED })}
        />
      </div>
      {/* A new search starts at the top of its list. */}
      {show === "all" && isWaiting && <Loading />}
      {show === "all" && !isWaiting && (
        <AllResults
          key={songFilter(search, stepsType)}
          packs={packs}
          songs={songs}
          search={search}
          onChange={onChange}
        />
      )}
      {show === "songs" && (
        <SongResults key={songFilter(search, stepsType)} search={search} onChange={onChange} onOpen={onChange} />
      )}
      {show === "charts" && (
        <ChartResults
          key={chartFilter(search, stepsType)}
          search={search}
          onChange={onChange}
          onOpen={onChange}
          onSort={(sort) => onChange({ sort })}
        />
      )}
      {show === "packs" && isLoadingPacks && <Loading />}
      {show === "packs" && packs.length === 0 && !isLoadingPacks && (
        <NothingFits title="No packs" search={asked} onChange={onChange} />
      )}
      {show === "packs" && packs.length > 0 && (
        <PackTree
          groups={found}
          open={search}
          onChange={onChange}
          orderBy={packOrder(search)}
          onOrderBy={(sort) => onChange({ sort })}
        />
      )}
      {search.q !== undefined && (
        <Button asChild variant="ghost" className="shrink-0 self-start text-primary">
          <Link to="/discover" search={{ q: search.q, ...(show !== "charts" && { show }) }}>
            <CompassIcon />
            <span className="truncate">Look for “{search.q}” in Discover</span>
          </Link>
        </Button>
      )}
    </>
  );
}

/** The packs in the order in which the server found them. */
function bestFirst(packs: PackGroup["packs"], found: string[] = []): PackGroup["packs"] {
  const places = new Map(found.map((path, place) => [path, place]));
  return packs.toSorted((a, b) => (places.get(a.path) ?? 0) - (places.get(b.path) ?? 0));
}

type AllResultsProps = Pick<SearchResultsProps, "onChange"> & {
  search: SongSearch;
  packs: PackGroup["packs"];
  songs: ReturnType<typeof useFoundSongs>;
};

/** The first few packs and songs. The charts have only their own tab, because here they would be the same songs again. */
function AllResults({ packs, songs, search, onChange }: AllResultsProps) {
  const page = songs.data?.pages[0];
  useSongList(page?.songs ?? [], search, onChange);
  if (songs.error) return <ErrorNotice error={songs.error} />;
  if (!page) return <Loading />;
  if (packs.length + page.totalSize === 0)
    return <NothingFits title="Nothing found" search={search} onChange={onChange} />;
  return (
    <ListBox>
      <Few name="Packs" total={packs.length} onAll={() => onChange({ show: "packs" })}>
        <PackList packs={packs.slice(0, FEW)} onOpen={(pack) => onChange({ show: "packs", pack, ...CLOSED })} />
      </Few>
      <Few name="Songs" total={page.totalSize} onAll={() => onChange({ show: "songs" })}>
        <SelectSongs name="Songs" songs={page.songs} open={search} onOpen={onChange} withPack levels={search} />
      </Few>
    </ListBox>
  );
}
