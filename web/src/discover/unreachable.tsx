import { useSiteNames } from "@/discover/use-catalogue";

const NAMES = new Intl.ListFormat("en-GB");

/** Says which sites did not answer, so that nobody thinks that they have nothing, or nothing new. */
export function Unreachable({ sites }: { sites: string[] }) {
  const nameOf = useSiteNames();
  if (sites.length === 0) return null;
  return (
    <output className="block text-muted-foreground">
      {NAMES.format(sites.map(nameOf))} {sites.length === 1 ? "does" : "do"} not answer now, so something new can be
      missing.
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
