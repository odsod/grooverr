import { timestampDate } from "@bufbuild/protobuf/wkt";

import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { type Indexer, Indexer_State } from "@/gen/api/grooverr/v1/indexer_pb";
import { dayWord, givesText, siteTrouble } from "@/settings/site-words";

type SiteLineProps = {
  site: Indexer;
  /** The names of its top lists. */
  rankings: string[];
  /** For a role that can only look. */
  disabled: boolean;
  onTurn: (enabled: boolean) => void;
  onTest: () => void;
  isTesting: boolean;
  /** The last test in this visit went well. */
  works: boolean;
};

/** One site: if Grooverr asks it, and how that goes. */
export function SiteLine(props: SiteLineProps) {
  const { site, rankings, disabled, onTurn, onTest, isTesting, works } = props;
  const { displayName, siteUrl, enabled } = site;
  return (
    <div className="grid grid-cols-1 gap-1 py-3 pr-3">
      <div className="flex items-center gap-2">
        <div className="min-w-0 flex-1">
          <h2 className="truncate font-medium">{displayName}</h2>
          <a
            href={siteUrl}
            target="_blank"
            rel="noreferrer"
            className="block truncate text-xs text-muted-foreground underline-offset-2 hover:underline"
          >
            {siteUrl.replace(/^https?:\/\//, "").replace(/\/$/, "")}
          </a>
        </div>
        <Button variant="outline" disabled={disabled || isTesting} onClick={onTest}>
          {isTesting ? "Asking" : "Test"}
        </Button>
        <Switch aria-label={displayName} checked={enabled} disabled={disabled} onCheckedChange={onTurn} />
      </div>
      <p className="text-muted-foreground">
        Gives {givesText(site)}.{rankings.length > 0 && ` Ranks by: ${[...new Set(rankings)].join(" · ")}.`}
      </p>
      <SiteState site={site} works={works} />
    </div>
  );
}

function SiteState({ site, works }: Pick<SiteLineProps, "site" | "works">) {
  if (site.state !== Indexer_State.ACTIVE)
    return (
      <p role="alert" className="wrap-anywhere text-destructive">
        {siteTrouble(site)}
      </p>
    );
  return (
    <p className="text-muted-foreground">
      {site.readTime ? `Its list is from ${dayWord(timestampDate(site.readTime))}.` : "Its list is not read yet."}
      {/* `ACTIVE` is also a site that nobody asked yet, so only a test says that it works. */}
      {works && <output className="text-primary"> It works.</output>}
    </p>
  );
}
