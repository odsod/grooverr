const TYPES = ["all", "packs", "songs"] as const;

/** What the address of Discover says: the words, or the list that shows whole, and what is open. */
export type DiscoverSearch = {
  q?: string | undefined;
  show?: (typeof TYPES)[number] | undefined;
  /** The only site to look at. */
  site?: string | undefined;
  /** The site whose popular packs show, or `new`. */
  list?: string | undefined;
  /** The paths of the rankings that a person chose, with `,` between them. */
  ranking?: string | undefined;
  /** The release of the open pack. */
  pack?: string | undefined;
  /** The list in which it is open, because a pack can be in two. */
  from?: string | undefined;
  /** The release of the open song. */
  song?: string | undefined;
};

/** Reads the address. What makes no sense in it is left out. */
export function readDiscoverSearch({
  q,
  show,
  site,
  list,
  ranking,
  pack,
  from,
  song,
}: Record<string, unknown>): DiscoverSearch {
  const type = TYPES.find((each) => each === show);
  return {
    // The router reads `?q=303` as a number.
    ...((typeof q === "string" || typeof q === "number") && q !== "" && { q: String(q) }),
    ...(type && { show: type }),
    ...(typeof site === "string" && { site }),
    ...(typeof list === "string" && { list }),
    ...(typeof ranking === "string" && { ranking }),
    ...(typeof pack === "string" && { pack }),
    ...(typeof from === "string" && { from }),
    ...(typeof song === "string" && { song }),
  };
}

/** If a person pasted the address of a file, and no words. */
export function isLink(q: string): boolean {
  return /^https?:\/\/\S+$/.test(q);
}
