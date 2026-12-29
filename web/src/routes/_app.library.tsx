import { createFileRoute } from "@tanstack/react-router";
import { ChevronsDownUpIcon, ChevronsUpDownIcon } from "lucide-react";

import { OpenChart } from "@/charts/open-chart";
import { Fold, useClosed } from "@/components/fold";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { PackRow } from "@/library/pack-row";
import { useLibrary } from "@/library/use-library";

/** What is open. As in the game, only one pack is. */
type LibrarySearch = { pack?: string | undefined; chart?: string | undefined };

export const Route = createFileRoute("/_app/library")({
  validateSearch: ({ pack, chart }: Record<string, unknown>): LibrarySearch => ({
    ...(typeof pack === "string" && { pack }),
    ...(typeof chart === "string" && { chart }),
  }),
  component: Library,
});

/** From series to pack to song, all in one list. */
function Library() {
  const open = Route.useSearch();
  const navigate = Route.useNavigate();
  // `replace`, so that the back button leaves the page and does not go through each song.
  const change = (next: LibrarySearch) => void navigate({ search: (now) => ({ ...now, ...next }), replace: true });
  const { data: groups, error, refetch } = useLibrary();
  const { closed, close, toggle } = useClosed("closed-series");

  const count = groups?.reduce((sum, { packs }) => sum + packs.length, 0) ?? 0;
  const foldName = closed.length > 0 ? "Open all series" : "Close all series";
  return (
    <Page
      title="Library"
      note={groups && packCount(count)}
      tools={
        groups &&
        count > 0 && (
          <Button
            variant="outline"
            size="icon"
            className="ml-auto"
            aria-label={foldName}
            title={foldName}
            onClick={() => close(closed.length > 0 ? [] : groups.map((group) => group.path))}
          >
            {closed.length > 0 ? <ChevronsUpDownIcon /> : <ChevronsDownUpIcon />}
          </Button>
        )
      }
      details={open.chart && <OpenChart path={open.chart} onOpen={(chart) => change({ chart })} />}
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
      {groups && count === 0 && <Notice title="No packs">The library has no packs yet.</Notice>}
      {groups && count > 0 && (
        <ListBox>
          {groups.map(({ path, name, packs }) => (
            <Fold
              key={path}
              name={name}
              note={packCount(packs.length)}
              isOpen={!closed.includes(path)}
              onToggle={() => toggle(path)}
            >
              {packs.map((pack) => (
                <PackRow
                  key={pack.path}
                  pack={pack}
                  isOpen={pack.path === open.pack}
                  onToggle={() => change({ pack: pack.path === open.pack ? undefined : pack.path, chart: undefined })}
                  chart={open.chart}
                  onChart={(chart) => change({ chart })}
                />
              ))}
            </Fold>
          ))}
        </ListBox>
      )}
    </Page>
  );
}

function packCount(count: number): string {
  return `${count.toLocaleString("en")} ${count === 1 ? "pack" : "packs"}`;
}
