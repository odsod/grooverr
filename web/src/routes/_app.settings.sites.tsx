import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { cn } from "cn";

import { meQuery } from "@/api/client";
import { ErrorNotice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { SortableList } from "@/components/sortable-list";
import { type Indexer, Indexer_State } from "@/gen/api/grooverr/v1/indexer_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { SiteLine } from "@/settings/site-line";
import { useSiteChanges, useSites } from "@/settings/use-sites";

const BOX = "rounded-lg border bg-card text-card-foreground";

export const Route = createFileRoute("/_app/settings/sites")({ component: Sites });

/** The sites that Discover searches, and which one comes first. */
function Sites() {
  const { data: me } = useSuspenseQuery(meQuery);
  const isAdmin = me.role === Role.ADMIN;
  const sites = useSites();
  const { turn, order, test } = useSiteChanges();
  const error = sites.error ?? turn.error ?? order.error ?? test.error;
  const withFiles = sites.data?.filter(({ hasReleases }) => hasReleases) ?? [];
  const withRankings = sites.data?.filter(({ hasReleases }) => !hasReleases) ?? [];
  const lineOf = (site: Indexer) => (
    <SiteLine
      site={site}
      disabled={!isAdmin}
      onTurn={(enabled) => turn.mutate({ path: site.path, enabled })}
      onTest={() => test.mutate(site.path)}
      isTesting={test.isPending && test.variables === site.path}
      works={test.data?.path === site.path && test.data.state === Indexer_State.ACTIVE}
    />
  );
  return (
    <Page from="Settings" title="Sites">
      <p className="max-w-3xl text-muted-foreground">
        Discover asks the sites that are on.
        {!isAdmin && " Only an Admin can change this."}
      </p>
      {error && <ErrorNotice error={error} />}
      {sites.isPending && <Loading />}
      {sites.data && (
        <div className="grid max-w-3xl content-start gap-6 overflow-y-auto">
          <section className="grid gap-2">
            <h2 className="font-display text-base">Download from</h2>
            <p className="text-muted-foreground">
              If several have the same pack, it comes from the one that is higher here.
            </p>
            <div className={BOX}>
              <SortableList
                items={withFiles.map((site) => ({ id: site.path, name: site.displayName, site }))}
                onMove={isAdmin ? (items) => order.mutate(items.map(({ site }) => site)) : undefined}
              >
                {({ site }) => lineOf(site)}
              </SortableList>
            </div>
          </section>
          <section className="grid gap-2">
            <h2 className="font-display text-base">Rankings from</h2>
            <p className="text-muted-foreground">These say what is good, and have no files.</p>
            <ul className={cn(BOX, "pl-3")}>
              {withRankings.map((site) => (
                <li key={site.path}>{lineOf(site)}</li>
              ))}
            </ul>
          </section>
        </div>
      )}
    </Page>
  );
}
