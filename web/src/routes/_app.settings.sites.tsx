import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { cn } from "cn";

import { meQuery } from "@/api/client";
import { ErrorNotice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { SortableList } from "@/components/sortable-list";
import { useRankings } from "@/discover/use-catalogue";
import { type Indexer, Indexer_Provides, Indexer_State } from "@/gen/api/grooverr/v1/indexer_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { BOX, Section } from "@/settings/section";
import { SiteLine } from "@/settings/site-line";
import { useSiteChanges, useSites } from "@/settings/use-sites";

export const Route = createFileRoute("/_app/settings/sites")({ component: Sites });

/** The sites that Discover searches, and which one comes first. */
function Sites() {
  const { data: me } = useSuspenseQuery(meQuery);
  const isAdmin = me.role === Role.ADMIN;
  const sites = useSites();
  const rankings = useRankings().data?.results ?? [];
  const { turn, order, test } = useSiteChanges();
  const error = sites.error ?? turn.error ?? order.error ?? test.error;
  const withFiles = sites.data?.filter(({ provides }) => provides.includes(Indexer_Provides.RELEASES)) ?? [];
  const withFacts = sites.data?.filter(({ provides }) => !provides.includes(Indexer_Provides.RELEASES)) ?? [];
  const lineOf = (site: Indexer) => (
    <SiteLine
      site={site}
      rankings={rankings.filter(({ path }) => path.startsWith(`${site.path}/`)).map(({ displayName }) => displayName)}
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
        <div className="grid max-w-3xl grid-cols-1 content-start gap-6 overflow-y-auto">
          <Section
            title="Download from"
            note="If several have the same pack, it comes from the one that is higher here."
          >
            <div className={BOX}>
              <SortableList
                items={withFiles.map((site) => ({ id: site.path, name: site.displayName, site }))}
                onMove={isAdmin ? (items) => order.mutate(items.map(({ site }) => site)) : undefined}
              >
                {({ site }) => lineOf(site)}
              </SortableList>
            </div>
          </Section>
          <Section
            title="Facts from"
            note="These say what is good, or more about a pack, and have no files. So they have no order."
          >
            <ul className={cn(BOX, "pl-3")}>
              {withFacts.map((site) => (
                <li key={site.path}>{lineOf(site)}</li>
              ))}
            </ul>
          </Section>
        </div>
      )}
    </Page>
  );
}
