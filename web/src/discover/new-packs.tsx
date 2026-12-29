import type { ReactNode } from "react";

import { counted } from "@/components/counted";
import { FEW, Few } from "@/components/few";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { Segments } from "@/components/segments";
import { Button } from "@/components/ui/button";
import { type Offer, siteOf } from "@/discover/offer";
import { type Opened, PackOffers, SongOffers } from "@/discover/release-rows";
import { Unreachable } from "@/discover/unreachable";
import { NEW, type OfferList, useNewPacks, useRankings, useSiteNames } from "@/discover/use-releases";
import { RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";
import { useSites } from "@/settings/use-sites";

type NewPacksProps = Omit<Opened, "onPack"> & {
  /** The only site to look at. */
  site: string | undefined;
  /** The list in which `pack` is open. */
  from: string | undefined;
  onPack: (pack: string | undefined, from: string) => void;
  /** The list that shows whole: a site's popular packs or songs, or `new`. */
  list: string | undefined;
  onList: (list: string) => void;
  /** The ranking that a person chose. */
  ranking: string | undefined;
  onRanking: (ranking: string) => void;
};

/** What the library does not have: first what is popular, then what is new. */
export function NewPacks({ site, list, onList, ranking, onRanking, from, pack, onPack, ...others }: NewPacksProps) {
  const rankings = useRankings();
  const nameOf = useSiteNames();
  const { data: sites = [] } = useSites();
  const releaseSites = new Set(sites.filter(({ hasReleases }) => hasReleases).map(({ path }) => path));
  const picked = (ranking ?? "").split(",").filter(Boolean);
  const shown = (rankings.data?.results ?? [])
    .filter(
      ({ entryType, path }) =>
        (site === undefined || siteOf(path) === site) &&
        (entryType === RankingEntry_Type.PACK ||
          (entryType === RankingEntry_Type.SONG && releaseSites.has(siteOf(path)))),
    )
    .toSorted((a, b) => a.entryType - b.entryType);
  const popular: List[] = [...Map.groupBy(shown, ({ entryType, path }) => `${entryType}:${siteOf(path)}`)].map(
    ([group, found]) => {
      // What is popular now moves more than what always was.
      const ofSite = found.toSorted((a, b) => (a.periodDays || Infinity) - (b.periodDays || Infinity));
      const hasPeriods = ofSite.some(({ periodDays }) => periodDays > 0);
      const chosen = (ofSite.find(({ path }) => picked.includes(path)) ?? ofSite[0])?.path ?? "";
      const options = ofSite.map((each) => ({
        value: each.path,
        name: hasPeriods ? periodName(each) : each.displayName,
      }));
      const kind = group.startsWith(`${RankingEntry_Type.PACK}:`) ? "packs" : "songs";
      const ranked = group.slice(group.indexOf(":") + 1);
      const choose = (next: string) =>
        onRanking([...picked.filter((path) => !ofSite.some((each) => each.path === path)), next].join(","));
      return {
        id: kind === "packs" ? ranked : `songs:${ranked}`,
        kind,
        source: chosen,
        name: kind === "packs" ? "Popular" : "Popular songs",
        note: `on ${nameOf(ranked)}`,
        tools: options.length > 1 && (
          <Segments
            label={hasPeriods ? "Popular when" : "Popular songs"}
            options={options}
            value={chosen}
            onChange={choose}
          />
        ),
      };
    },
  );
  const lists: List[] = [...popular, { id: NEW, kind: "packs", source: NEW, name: "New", site }];
  const openedIn = (id: string): Opened => ({
    ...others,
    pack: from === id ? pack : undefined,
    onPack: (next) => onPack(next, id),
  });
  const open = lists.find(({ id }) => id === list);
  const read = site === undefined ? rankings : { data: undefined, error: null };
  if (open) return <WholeList key={open.source} {...open} {...openedIn(open.id)} />;
  return (
    <>
      <Unreachable sites={read.data?.unreachable ?? []} read={read.data?.results ?? []} />
      {read.error && <ErrorNotice error={read.error} />}
      <ListBox>
        {rankings.isPending && site === undefined && <Loading />}
        {lists.map(({ id, ...each }) => (
          <FirstOf key={id} {...each} onAll={() => onList(id)} {...openedIn(id)} />
        ))}
      </ListBox>
    </>
  );
}

type List = OfferList & { id: string; kind: "packs" | "songs"; name: string; note?: string; tools?: ReactNode };
type ListProps = Opened & Omit<List, "id">;

function periodName({ periodDays }: Ranking): string {
  if (periodDays === 0) return "All time";
  return periodDays === 7 ? "This week" : `Last ${counted(periodDays, "day")}`;
}

/** Where the packs of a list come from, if nobody ranks them. */
function useAddedTo(offers: Offer[]): string {
  const nameOf = useSiteNames();
  const sites = new Set(offers.flatMap(({ releases: [first] }) => (first === undefined ? [] : [siteOf(first)])));
  return sites.size === 0 ? "" : `added to ${[...sites].map(nameOf).join(" and ")}`;
}

function FirstOf({ source, kind, site, name, note, tools, onAll, ...opened }: ListProps & { onAll: () => void }) {
  const { data, error } = useNewPacks({ source, site });
  const [first] = data?.pages ?? [];
  const addedTo = useAddedTo(first?.offers ?? []);
  if (error) return <ErrorNotice error={error} />;
  const heading = { name, note: note ?? addedTo, tools, onAll };
  // A site can take some seconds, and the other lists do not wait for it.
  if (!first)
    return (
      <Few {...heading} total={1}>
        <Loading />
      </Few>
    );
  // For a ranking, the sites with files are the same ones that "New" speaks of.
  const missing = source === NEW && first.unreachable.length > 0 && (
    <div className="border-b p-3">
      <Unreachable sites={first.unreachable} read={first.read} />
    </div>
  );
  if (missing && first.totalSize === 0) return missing;
  return (
    // An empty list says why it is empty.
    <Few {...heading} total={Math.max(1, first.totalSize)}>
      {missing}
      {first.totalSize === 0 && (
        <p className="border-b p-3 text-muted-foreground">The library has all that a site offers.</p>
      )}
      <OfferRows kind={kind} offers={first.offers.slice(0, FEW)} {...opened} />
    </Few>
  );
}

function WholeList({ source, kind, site, name, note, tools, ...opened }: ListProps) {
  const packs = useNewPacks({ source, site });
  const offers = packs.data?.pages.flatMap((page) => page.offers) ?? [];
  const addedTo = useAddedTo(offers);
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-display text-base">
          {name} <span className="ml-2 text-sm text-muted-foreground">{note ?? addedTo}</span>
        </h2>
        {tools}
      </div>
      <Unreachable
        sites={packs.data?.pages[0]?.unreachable ?? []}
        read={packs.data?.pages.flatMap(({ read }) => read) ?? []}
      />
      {packs.error && <ErrorNotice error={packs.error} />}
      {packs.isPending && <Loading />}
      {packs.data && offers.length === 0 && (
        <Notice title="Nothing new">The library has all that a site offers.</Notice>
      )}
      {offers.length > 0 && (
        <ListBox>
          <OfferRows kind={kind} offers={offers} {...opened} />
          {packs.hasNextPage && (
            <Button
              variant="ghost"
              className="w-full"
              disabled={packs.isFetchingNextPage}
              onClick={() => void packs.fetchNextPage()}
            >
              Show more
            </Button>
          )}
        </ListBox>
      )}
    </>
  );
}

function OfferRows({ kind, offers, ...opened }: Opened & { kind: List["kind"]; offers: Offer[] }) {
  return kind === "songs" ? (
    <SongOffers offers={offers} song={opened.song} onSong={opened.onSong} onGet={opened.onGet} />
  ) : (
    <PackOffers offers={offers} {...opened} />
  );
}
