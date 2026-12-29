import { type Timestamp, timestampDate } from "@bufbuild/protobuf/wkt";

import { siteOf } from "@/discover/offer";
import { useSiteNames } from "@/discover/use-releases";

type UnreachableProps = {
  sites: string[];
  /** What shows. Something of a site that does not answer is from an earlier time. */
  read: { path: string; readTime?: Timestamp | undefined }[];
};

/** Says which sites did not answer, so that nobody thinks that they have nothing, or nothing new. */
export function Unreachable({ sites, read }: UnreachableProps) {
  const nameOf = useSiteNames();
  if (sites.length === 0) return null;
  const old = read
    .filter(({ path }) => sites.includes(siteOf(path)))
    .flatMap(({ readTime }) => (readTime ? [timestampDate(readTime).getTime()] : []));
  const since =
    old.length > 0 && new Date(Math.min(...old)).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });
  return (
    <output className="block text-muted-foreground">
      {sites.map(nameOf).join(" and ")} {sites.length === 1 ? "does" : "do"} not answer now, so{" "}
      {since === false ? "something can be missing." : `you see what was there on ${since}.`}
    </output>
  );
}
