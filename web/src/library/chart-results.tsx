import { useInfiniteQuery } from "@connectrpc/connect-query";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { keepPreviousData } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";

import { ChartList } from "@/charts/chart-list";
import { useHearts } from "@/charts/use-hearts";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { NothingFits } from "@/library/nothing-fits";
import { chartFilter, type LibrarySearch, type SongSearch } from "@/library/search";
import { usePreviewList } from "@/preview/use-preview-list";
import { allPagesOf } from "@/selection/all-pages-of";
import { lineOfChart } from "@/selection/lines";
import { SelectionBar } from "@/selection/selection-bar";
import { useSelection } from "@/selection/use-selection";
import { shortcuts } from "@/shortcuts";
import type { Opened } from "@/songs/open-search";
import { usePlayStyle } from "@/songs/play-style";

/** Large enough to go far at once, and still an answer of some milliseconds. */
const PAGE_SIZE = 500;

type ChartResultsProps = {
  search: SongSearch;
  onChange: (change: LibrarySearch) => void;
  onOpen: (next: Opened) => void;
  onSort: (sort: string) => void;
};

/** The charts of all packs that fit a search, one row for each, to compare them. */
export function ChartResults({ search, onChange, onOpen, onSort }: ChartResultsProps) {
  const { stepsType } = usePlayStyle();
  const list = useInfiniteQuery(
    ChartService.method.listCharts,
    {
      filter: chartFilter(search, stepsType),
      orderBy: search.sort ?? "display_name,level",
      maxPageSize: PAGE_SIZE,
      pageToken: "",
    },
    {
      pageParamKey: "pageToken",
      getNextPageParam: (page) => page.nextPageToken || undefined,
      placeholderData: keepPreviousData,
      // Else each return to the tab reads all pages again. A library changes seldom.
      staleTime: 5 * 60_000,
    },
  );
  const charts = useMemo(() => list.data?.pages.flatMap((page) => page.results) ?? [], [list.data]);
  const total = list.data?.pages.at(-1)?.totalSize ?? 0;
  const { fetchNextPage } = list;
  const more = useCallback(() => void fetchNextPage(), [fetchNextPage]);
  const canLoad = list.hasNextPage && !list.isFetching && !list.isError;

  const { hearts, error: heartError, change } = useHearts();
  const setHeart = useCallback((chart: Chart, on: boolean) => change({ paths: [chart.path], on }), [change]);
  // Without the hearts of now, nobody knows what a press means.
  const onHeart = hearts ? setHeart : undefined;

  const index = charts.findIndex((chart) => chart.path === search.chart);
  const move = (count: number) => {
    const next = charts[Math.min(Math.max(index + count, 0), charts.length - 1)];
    if (next) onOpen(openedOf(next));
  };
  useHotkeys([
    { hotkey: shortcuts.next, callback: () => move(1) },
    { hotkey: shortcuts.previous, callback: () => move(-1) },
    { hotkey: shortcuts.nextPage, callback: () => move(10) },
    { hotkey: shortcuts.previousPage, callback: () => move(-10) },
    { hotkey: shortcuts.first, callback: () => move(-Infinity) },
  ]);
  const listed = useMemo(
    () =>
      charts.flatMap(({ path, steps: [steps] }) =>
        steps ? [{ song: steps.song, charts: [{ chart: path, difficulty: steps.difficulty }] }] : [],
      ),
    [charts],
  );
  usePreviewList(listed, {
    onFollow:
      search.chart === undefined ? undefined : ({ chart, song }) => chart !== undefined && onOpen({ chart, song }),
    onMore: canLoad ? more : undefined,
  });

  const selection = useSelection({
    ids: charts.map(({ path }) => path),
    total,
    loadAll: async () => (await allPagesOf(list))?.flatMap(({ results }) => results.map(({ path }) => path)),
  });

  const error = heartError ?? list.error;
  return (
    <>
      {error && (
        <ErrorNotice
          error={error}
          action={
            list.error && (
              <Button variant="outline" onClick={() => void (list.data ? fetchNextPage() : list.refetch())}>
                Try again
              </Button>
            )
          }
        />
      )}
      {list.isPending && <Loading />}
      {list.data && total === 0 && <NothingFits title="No charts" search={search} onChange={onChange} />}
      {total > 0 && (
        <ChartList
          // Another order starts at its top.
          key={search.sort}
          charts={charts}
          total={total}
          open={search.chart}
          hearts={hearts}
          sort={search.sort}
          onSort={onSort}
          onHeart={onHeart}
          onOpen={(chart) => onOpen(openedOf(chart))}
          selection={selection}
          onMore={canLoad ? more : undefined}
        />
      )}
      {selection.chosen && (
        <SelectionBar
          lines={charts.filter(({ path }) => selection.chosen?.has(path)).map(lineOfChart)}
          what="chart"
          open={search}
          onEnd={selection.onSwitch}
        />
      )}
    </>
  );
}

/** The list shows a chart once, with the level and the name of its first song. */
function openedOf({ path, steps: [steps] }: Chart): Opened {
  return { chart: path, song: steps?.song };
}
