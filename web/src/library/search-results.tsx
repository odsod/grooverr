import { useQuery } from "@connectrpc/connect-query";
import { keepPreviousData } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { CompassIcon } from "lucide-react";

import { FEW, Few } from "@/components/few";
import { ErrorNotice, Notice } from "@/components/notice";
import { PackHeadings } from "@/components/pack-row";
import { ListBox, Loading } from "@/components/page";
import { ResultTabs } from "@/components/result-tabs";
import { Button } from "@/components/ui/button";
import { LIBRARY_NUMBERS } from "@/discover/pack-facts";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { ChartResults } from "@/library/chart-results";
import { LibraryPacks, PackTree } from "@/library/pack-tree";
import {
  chartFilter,
  findPacks,
  hasPackFilter,
  hasSongFilter,
  type LibrarySearch,
  songFilter,
  type SongSearch,
} from "@/library/search";
import { SearchFilters } from "@/library/search-filters";
import { SongResults } from "@/library/song-results";
import { useFoundSongs } from "@/library/use-found-songs";
import type { PackGroup } from "@/library/use-library";
import { usePlayStyle } from "@/songs/play-style";
import { SongRow } from "@/songs/song-row";
import { useSongList } from "@/songs/use-song-list";

type SearchResultsProps = {
  /** All packs of the chosen style. */
  groups: PackGroup[];
  search: LibrarySearch;
  onChange: (change: LibrarySearch) => void;
};

/** What a search finds, with a tab for each type. */
export function SearchResults({ groups, search: asked, onChange }: SearchResultsProps) {
  const { show = "all", q, event, tag } = asked;
  const { stepsType } = usePlayStyle();
  const isOfPacks = hasPackFilter(asked);
  // Without words and without a filter for packs, all would fit.
  const found = (q === undefined && !isOfPacks) || hasSongFilter(asked) ? [] : findPacks(groups, asked);
  const search: SongSearch = {
    ...asked,
    packs: isOfPacks
      ? findPacks(groups, { event, tag }).flatMap((group) => group.packs.map(({ path }) => path))
      : undefined,
  };
  const packs = found.flatMap((group) => group.packs);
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
    { type: "charts", name: "Charts", total: charts.data?.totalSize },
  ] as const;
  const onOpen = (chart: string) => onChange({ chart });
  return (
    <>
      <div className="flex flex-col gap-2 lg:flex-row lg:items-center lg:gap-6">
        <ResultTabs tabs={tabs} value={show} onChange={(type) => onChange({ show: type })} />
        <SearchFilters
          packs={groups.flatMap((group) => group.packs)}
          search={asked}
          onChange={(next) => onChange({ ...next, chart: undefined })}
        />
      </div>
      {/* A new search starts at the top of its list. */}
      {show === "all" && (
        <AllResults
          key={songFilter(search, stepsType)}
          packs={packs}
          songs={songs}
          search={search}
          onChange={onChange}
        />
      )}
      {show === "songs" && <SongResults key={songFilter(search, stepsType)} search={search} onOpen={onOpen} />}
      {show === "charts" && (
        <ChartResults
          key={chartFilter(search, stepsType)}
          search={search}
          onOpen={onOpen}
          onSort={(sort) => onChange({ sort })}
        />
      )}
      {show === "packs" && packs.length === 0 && <Notice title="No packs">No pack or series fits the search.</Notice>}
      {show === "packs" && packs.length > 0 && <PackTree groups={found} open={search} onChange={onChange} />}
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

type AllResultsProps = Pick<SearchResultsProps, "onChange"> & {
  search: SongSearch;
  packs: PackGroup["packs"];
  songs: ReturnType<typeof useFoundSongs>;
};

/** The first few packs and songs. The charts have only their own tab, because here they would be the same songs again. */
function AllResults({ packs, songs, search, onChange }: AllResultsProps) {
  const page = songs.data?.pages[0];
  const onOpen = (chart: string) => onChange({ chart });
  useSongList(page?.songs ?? [], search.chart, onOpen);
  if (songs.error) return <ErrorNotice error={songs.error} />;
  if (!page) return <Loading />;
  if (packs.length + page.totalSize === 0)
    return <Notice title="Nothing found">No pack or song fits the search.</Notice>;
  return (
    <ListBox>
      <Few name="Packs" total={packs.length} onAll={() => onChange({ show: "packs" })}>
        <div className="@container">
          <PackHeadings numbers={LIBRARY_NUMBERS} />
          <ul>
            <LibraryPacks
              packs={packs.slice(0, FEW)}
              // Its songs need more room than there is here.
              open={{}}
              onToggle={(pack) => onChange({ show: "packs", pack, chart: undefined })}
              onChart={onOpen}
            />
          </ul>
        </div>
      </Few>
      <Few name="Songs" total={page.totalSize} onAll={() => onChange({ show: "songs" })}>
        <ul aria-label="Songs">
          {page.songs.map((each) => (
            <SongRow key={each.song.path} {...each} open={search.chart} onOpen={onOpen} withPack levels={search} />
          ))}
        </ul>
      </Few>
    </ListBox>
  );
}
