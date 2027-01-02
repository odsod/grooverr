import { cn } from "cn";
import { ExternalLinkIcon, RefreshCwIcon } from "lucide-react";
import { useState } from "react";

import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { Site } from "@/gen/api/grooverr/v1/site_pb";
import { type SiteProfile, SiteProfile_State } from "@/gen/api/grooverr/v1/site_profile_pb";
import { aboutText, stateText } from "@/players/site-profile-words";
import {
  isReading,
  useLinks,
  useSiteProfile,
  useSiteProfileChanges,
  useSiteProfiles,
  useSitesWithPlayers,
} from "@/players/use-site-profiles";

/** Who a player is on each site, so that the plays from there show among their own. */
export function SiteLinks({ player }: { player: string }) {
  const { sites, error: sitesError } = useSitesWithPlayers();
  const { data, error } = useLinks(player);
  const { link, refresh } = useSiteProfileChanges();
  const failed = error ?? sitesError ?? link.error ?? refresh.error;
  const links = data?.siteProfiles ?? [];
  const setLink = (site: Site, path?: string) => {
    const others = links.filter((each) => !each.startsWith(`${site.path}/`));
    link.mutate({ player, siteProfiles: path === undefined ? others : [...others, path] });
  };
  return (
    <>
      {failed && <ErrorNotice error={failed} />}
      {data &&
        sites?.map((site) => {
          const linked = links.find((each) => each.startsWith(`${site.path}/`));
          return linked === undefined ? (
            <FindPlayer key={site.path} site={site} isSaving={link.isPending} onFound={(path) => setLink(site, path)} />
          ) : (
            <LinkedPlayer
              key={site.path}
              site={site}
              path={linked}
              onRefresh={() => refresh.mutate(linked)}
              onUnlink={() => setLink(site)}
            />
          );
        })}
      {data && sites?.length === 0 && (
        <p className="p-3 text-muted-foreground">No site that is on has players. An Admin can turn one on in Sites.</p>
      )}
    </>
  );
}

type LinkedPlayerProps = { site: Site; path: string; onRefresh: () => void; onUnlink: () => void };

function LinkedPlayer({ site, path, onRefresh, onUnlink }: LinkedPlayerProps) {
  const { data: player, error } = useSiteProfile(path);
  if (!player && error) return <ErrorNotice error={error} />;
  if (!player) return <output aria-label="Loading" className="block h-20 animate-pulse bg-muted" />;
  const isBusy = isReading(player);
  return (
    <div className="flex flex-wrap items-center gap-3 p-3">
      <div className="min-w-48 flex-1">
        <SitePage player={player} site={site} />
        <p className="text-muted-foreground">{aboutText(player)}</p>
        <output
          className={cn(
            "block",
            player.state === SiteProfile_State.FAILED ? "text-destructive" : "text-muted-foreground",
          )}
        >
          {stateText(player)}
        </output>
      </div>
      <Button variant="outline" disabled={isBusy} onClick={onRefresh}>
        <RefreshCwIcon className={cn(isBusy && "animate-spin")} />
        Refresh
      </Button>
      <Button variant="outline" onClick={onUnlink}>
        Unlink
      </Button>
    </div>
  );
}

type FindPlayerProps = { site: Site; isSaving: boolean; onFound: (path: string) => void };

/** A name can belong to somebody else, so a person looks at who it is before they choose. */
function FindPlayer({ site, isSaving, onFound }: FindPlayerProps) {
  const [words, setWords] = useState<string>();
  const { data, error, isFetching, refetch } = useSiteProfiles(words, site.path, words !== undefined);
  const isDown = data?.unreachable.includes(site.path) ?? false;
  return (
    <div className="grid gap-3 p-3">
      <form
        className="flex flex-wrap items-end gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          const next = textOf(new FormData(event.currentTarget), "name").trim() || undefined;
          setWords(next);
          // The same words ask again, such as after the site was down.
          if (next !== undefined && next === words) void refetch();
        }}
      >
        <div className="min-w-48 flex-1">
          <Field label={`Name on ${site.displayName}`} name="name" required />
        </div>
        <Button type="submit" disabled={isFetching}>
          Find
        </Button>
      </form>
      {error && <ErrorNotice error={error} />}
      {isFetching && <output className="animate-pulse text-muted-foreground">Asking {site.displayName}…</output>}
      {isDown && <p>{site.displayName} does not answer now. Try again later.</p>}
      {data && !isDown && data.results.length === 0 && <p>{site.displayName} has nobody with this name.</p>}
      {data && data.results.length > 0 && (
        <ul aria-label={`Players on ${site.displayName}`} className="divide-y rounded-lg border">
          {data.results.map((player) => (
            <li key={player.path} className="flex items-center gap-3 p-3">
              <div className="min-w-0 flex-1">
                <SitePage player={player} site={site} />
                <p className="text-muted-foreground">{aboutText(player)}</p>
              </div>
              <Button
                variant="outline"
                aria-label={`Link ${player.displayName}`}
                disabled={isSaving}
                onClick={() => onFound(player.path)}
              >
                Link
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** The name leads to the page on the site, which shows best who it is. */
function SitePage({ player, site }: { player: SiteProfile; site: Site }) {
  return (
    <a
      href={player.pageUrl}
      target="_blank"
      rel="noreferrer"
      className="inline-flex max-w-full items-center gap-1.5 font-medium outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
    >
      <span className="truncate">
        {player.displayName} on {site.displayName}
      </span>
      <ExternalLinkIcon className="size-3.5 shrink-0" />
    </a>
  );
}
