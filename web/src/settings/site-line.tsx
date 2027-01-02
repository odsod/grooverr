import { timestampDate } from "@bufbuild/protobuf/wkt";

import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { type Site, Site_State } from "@/gen/api/grooverr/v1/site_pb";
import { dayWord, givesText, isInTrouble, siteTrouble } from "@/settings/site-words";

type SiteLineProps = {
  site: Site;
  /** For a role that can only look. */
  disabled: boolean;
  onTurn: (enabled: boolean) => void;
  onTest: () => void;
  isTesting: boolean;
  /** One is tested at a time, this one or another. */
  canTest: boolean;
  /** The last test in this visit went well. */
  works: boolean;
};

/** One site: if Grooverr asks it, and how that goes. */
export function SiteLine(props: SiteLineProps) {
  const { site, disabled, onTurn, onTest, isTesting, canTest, works } = props;
  const { displayName, pageUrl, enabled } = site;
  return (
    <div className="grid grid-cols-1 gap-1 py-3 pr-3">
      <div className="flex items-center gap-2">
        <div className="min-w-0 flex-1">
          <h2 className="truncate font-medium">{displayName}</h2>
          <a
            href={pageUrl}
            target="_blank"
            rel="noreferrer"
            className="block truncate text-xs text-muted-foreground underline-offset-2 hover:underline"
          >
            {pageUrl.replace(/^https?:\/\//, "").replace(/\/$/, "")}
          </a>
        </div>
        <Button variant="outline" disabled={disabled || !canTest} onClick={onTest}>
          {isTesting ? "Asking" : "Test"}
        </Button>
        <Switch aria-label={displayName} checked={enabled} disabled={disabled} onCheckedChange={onTurn} />
      </div>
      <p className="text-muted-foreground">Gives {givesText(site)}.</p>
      <SiteState site={site} works={works} />
    </div>
  );
}

function listText({ state, readTime }: Site): string {
  if (state === Site_State.INITIALIZING) return "Grooverr reads its list now.";
  return readTime ? `Its list is from ${dayWord(timestampDate(readTime))}.` : "Its list is not read yet.";
}

function SiteState({ site, works }: Pick<SiteLineProps, "site" | "works">) {
  if (isInTrouble(site))
    return (
      <p role="alert" className="wrap-anywhere text-destructive">
        {siteTrouble(site)}
      </p>
    );
  return (
    <p className="text-muted-foreground">
      {listText(site)}
      {/* `ACTIVE` is also a site that nobody asked yet, so only a test says that it works. */}
      {works && <output className="text-primary"> It works.</output>}
    </p>
  );
}
