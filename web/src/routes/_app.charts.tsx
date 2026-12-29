import { useInfiniteQuery } from "@connectrpc/connect-query";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { keepPreviousData } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { useCallback, useMemo, useRef } from "react";

import { ChartDetails } from "@/charts/chart-details";
import { ChartFilters } from "@/charts/chart-filters";
import { ChartList } from "@/charts/chart-list";
import { chartFilter, type ChartSearch, readChartSearch } from "@/charts/search";
import { useHearts } from "@/charts/use-hearts";
import { ErrorNotice, Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { type Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { shortcuts } from "@/shortcuts";

export const Route = createFileRoute("/_app/charts")({
  validateSearch: readChartSearch,
  component: Charts,
});

/** Large enough to go far at once, and still an answer of some milliseconds. */
const PAGE_SIZE = 500;

function Charts() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  const searchRef = useRef<HTMLInputElement>(null);

  const list = useInfiniteQuery(
    ChartService.method.listCharts,
    { filter: chartFilter(search), maxPageSize: PAGE_SIZE, pageToken: "" },
    {
      pageParamKey: "pageToken",
      getNextPageParam: (page) => page.nextPageToken || undefined,
      // The old list stays until the new one is there.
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
  const setHeart = useCallback((chart: Chart, on: boolean) => change({ chart: chart.path, on }), [change]);
  // Without the hearts of now, nobody knows what a press means.
  const onHeart = hearts ? setHeart : undefined;

  // `replace`, so that the back button leaves the page and does not go through each chart.
  const open = useCallback(
    (chart: string | undefined) => void navigate({ search: (old) => ({ ...old, chart }), replace: true }),
    [navigate],
  );
  const openChart = useCallback((chart: Chart) => open(chart.path), [open]);
  const changeSearch = (changed: ChartSearch) =>
    void navigate({ search: (old) => readChartSearch({ ...old, ...changed }), replace: true });

  const index = charts.findIndex((chart) => chart.path === search.chart);
  const move = (steps: number) => {
    const next = Math.min(Math.max(index + steps, 0), charts.length - 1);
    open(charts[next]?.path);
  };
  const toggleHeart = () => {
    const chart = charts[index];
    if (chart) onHeart?.(chart, !hearts?.has(chart.path));
  };
  useHotkeys([
    { hotkey: shortcuts.search, callback: () => searchRef.current?.focus() },
    { hotkey: shortcuts.next, callback: () => move(1) },
    { hotkey: shortcuts.previous, callback: () => move(-1) },
    { hotkey: shortcuts.nextPage, callback: () => move(10) },
    { hotkey: shortcuts.previousPage, callback: () => move(-10) },
    { hotkey: shortcuts.first, callback: () => open(charts[0]?.path) },
    { hotkey: shortcuts.heart, callback: toggleHeart },
    { hotkey: shortcuts.close, callback: () => open(undefined) },
  ]);

  return (
    <main className="flex min-h-0 flex-1 flex-col gap-3 p-3 md:p-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <h1 className="font-title text-lg">Charts</h1>
        <output className="text-muted-foreground tabular-nums">{list.data && total.toLocaleString("en")}</output>
        <div className="w-full md:w-auto md:flex-1">
          <ChartFilters value={search} onChange={changeSearch} searchRef={searchRef} />
        </div>
      </div>
      {heartError && <ErrorNotice error={heartError} />}
      {list.error && (
        <ErrorNotice
          error={list.error}
          action={
            <Button variant="outline" onClick={() => void list.refetch()}>
              Try again
            </Button>
          }
        />
      )}
      {list.data && total === 0 && (
        <Notice title="No charts">The library has no charts yet, or none fits the search.</Notice>
      )}
      <div className="flex min-h-0 flex-1 gap-4">
        {list.isPending && <div className="flex-1 animate-pulse rounded-lg bg-muted" />}
        {total > 0 && (
          <ChartList
            // A new search starts at its top.
            key={chartFilter(search)}
            charts={charts}
            total={total}
            open={search.chart}
            hearts={hearts}
            onHeart={onHeart}
            onOpen={openChart}
            onMore={canLoad ? more : undefined}
          />
        )}
        {search.chart && (
          <aside className="fixed inset-x-0 bottom-0 z-10 max-h-[55dvh] overflow-y-auto p-2 md:static md:max-h-none md:w-80 md:shrink-0 md:p-0">
            <ChartDetails
              path={search.chart}
              heart={hearts?.has(search.chart) ?? false}
              onHeart={onHeart}
              onOpen={openChart}
              onClose={() => open(undefined)}
            />
          </aside>
        )}
      </div>
    </main>
  );
}
