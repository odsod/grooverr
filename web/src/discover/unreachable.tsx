import { useSiteNames } from "@/discover/use-catalogue";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";
import { siteTrouble } from "@/settings/site-words";
import { useSites } from "@/settings/use-sites";

const NAMES = new Intl.ListFormat("en-GB");

/** Says which sites did not answer and why, so that nobody thinks that they have nothing, or nothing new. */
export function Unreachable({ sites }: { sites: string[] }) {
  const { data = [] } = useSites();
  const found = data.filter(({ path }) => sites.includes(path));
  if (found.length === 0) return null;
  const down = found.filter(({ problems: [problem] }) => !problem || problem.reason === Problem_Reason.SITE_DOWN);
  // Without the internet, all of them are down for one reason.
  const isMany = down.length > 1;
  return (
    <output className="block text-muted-foreground">
      {isMany && `Grooverr gets nothing from ${NAMES.format(down.map(({ displayName }) => displayName))} now.`}
      {found
        .filter((site) => !isMany || !down.includes(site))
        .map((site) => (
          <span key={site.path} className="block">
            {siteTrouble(site)}
          </span>
        ))}
    </output>
  );
}

/** Says which sites Grooverr reads now. The page asks again by itself. */
export function Reading({ sites }: { sites: string[] }) {
  const nameOf = useSiteNames();
  if (sites.length === 0) return null;
  return (
    <output className="block animate-pulse text-muted-foreground">
      Grooverr reads {NAMES.format(sites.map(nameOf))} now. More can come.
    </output>
  );
}
