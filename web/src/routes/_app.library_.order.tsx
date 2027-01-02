import { createFileRoute, Link } from "@tanstack/react-router";
import { cn } from "cn";
import { PlusIcon } from "lucide-react";
import { useState } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { SortableList } from "@/components/sortable-list";
import { Button } from "@/components/ui/button";
import type { Series } from "@/gen/api/grooverr/v1/series_pb";
import { useOrderPreview, useOrderSeries, useSeries } from "@/library/use-series-order";
import { useCanOrder, useIsEditor } from "@/playlists/use-can-change";
import { BOX, Section } from "@/settings/section";

export const Route = createFileRoute("/_app/library_/order")({ component: SeriesOrder });

/** Which series the game shows first. */
function SeriesOrder() {
  const { data, error } = useSeries();
  const isEditor = useIsEditor();
  const canChange = useCanOrder();
  return (
    <Page from={<Link to="/library">Library</Link>} title="Order series">
      {error && <ErrorNotice error={error} />}
      {!data && !error && <Loading />}
      {data?.length === 0 && <Notice title="No series">A pack is in a series if its maker says so.</Notice>}
      {data && data.length > 0 && !canChange && (
        <Notice title={isEditor ? "A song folder is read-only" : "Only an Editor can change the order"}>
          {isEditor && "The order is in the files of all packs, so Grooverr must be able to write in each song folder."}
        </Notice>
      )}
      {data && data.length > 0 && canChange && <OrderEditor all={data} />}
    </Page>
  );
}

function OrderEditor({ all }: { all: Series[] }) {
  // Not set as long as nobody changed anything, so that the page shows what the server has.
  const [draft, setDraft] = useState<Series[]>();
  const ordered = draft ?? all.filter(({ position }) => position > 0);
  const byName = all
    .filter(({ path }) => !ordered.some((series) => series.path === path))
    .toSorted((a, b) => a.displayName.localeCompare(b.displayName, "en"));
  const preview = useOrderPreview(all, ordered);
  const save = useOrderSeries();
  const error = save.error ?? preview.error;
  // Not known while the server looks, and after an error.
  const changes = preview.data;
  const unchanged = save.isSuccess ? "Saved. The game shows it at its next start." : "The game has this order.";
  const edit = (next?: Series[]) => {
    save.reset();
    setDraft(next);
  };
  return (
    <>
      <div className="flex max-w-3xl flex-wrap items-center gap-x-4 gap-y-2">
        <output className="min-w-48 flex-1 text-muted-foreground tabular-nums">
          {changes === 0 ? unchanged : changes && `Save changes ${counted(changes, "pack")}.`}
        </output>
        {draft && (
          <Button variant="ghost" onClick={() => edit()} disabled={save.isPending}>
            Cancel
          </Button>
        )}
        <Button
          disabled={!changes || preview.isPlaceholderData || preview.isError || save.isPending}
          onClick={() => save.mutate({ all, ordered }, { onSuccess: () => setDraft(undefined) })}
        >
          Save
        </Button>
      </div>
      {error && <ErrorNotice error={error} />}
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="grid max-w-3xl gap-6">
          <Section title="First, in this order">
            {ordered.length === 0 ? (
              <p className="text-muted-foreground">None yet. Add those that you play most from the list below.</p>
            ) : (
              <div className={BOX}>
                <SortableList
                  items={ordered.map((series) => ({ id: series.path, name: series.displayName, series }))}
                  onMove={(items) => edit(items.map(({ series }) => series))}
                  onRemove={({ id }) => edit(ordered.filter(({ path }) => path !== id))}
                >
                  {({ series }) => <SeriesName series={series} />}
                </SortableList>
              </div>
            )}
          </Section>
          {byName.length > 0 && (
            <Section title="Then the others, by name">
              <ul aria-label="By name" className={cn(BOX, "py-1")}>
                {byName.map((series) => (
                  <li key={series.path} className="flex items-center gap-2 pl-3">
                    <SeriesName series={series} />
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Add ${series.displayName}`}
                      onClick={() => edit([...ordered, series])}
                    >
                      <PlusIcon />
                    </Button>
                  </li>
                ))}
              </ul>
            </Section>
          )}
        </div>
      </div>
    </>
  );
}

function SeriesName({ series: { displayName, packCount } }: { series: Series }) {
  return (
    <span className="flex min-w-0 flex-1 items-baseline gap-3">
      <span className="truncate font-medium">{displayName}</span>
      <span className="shrink-0 text-xs text-muted-foreground tabular-nums">{counted(packCount, "pack")}</span>
    </span>
  );
}
