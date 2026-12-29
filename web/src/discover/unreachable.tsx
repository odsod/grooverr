import { useSiteNames } from "@/discover/use-releases";

/** Says which sites did not answer, so that nobody thinks that they have nothing. */
export function Unreachable({ sites }: { sites: string[] }) {
  const nameOf = useSiteNames();
  if (sites.length === 0) return null;
  const names = sites.map(nameOf).join(" and ");
  return (
    <output className="text-muted-foreground">
      {names} {sites.length === 1 ? "does" : "do"} not answer now, so something can be missing.
    </output>
  );
}
