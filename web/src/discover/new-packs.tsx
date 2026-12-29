import type { ReactNode } from "react";

import { counted } from "@/components/counted";
import { FEW, Few } from "@/components/few";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { Segments } from "@/components/segments";
import { Button } from "@/components/ui/button";
import { type Offer, siteOf } from "@/discover/offer";
import { type Opened, PackOffers } from "@/discover/release-rows";
import { Unreachable } from "@/discover/unreachable";
import { NEW, useNewPacks, usePackRankings, useSiteNames } from "@/discover/use-releases";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";

type NewPacksProps = Omit<Opened, "onPack"> & {
  /** The list in which `pack` is open. */
  from: string | undefined;
  onPack: (pack: string | undefined, from: string) => void;
  /** The list that shows whole: the site whose popular packs these are, or `new`. */
  list: string | undefined;
  onList: (list: string) => void;
  /** The ranking that a person chose. */
  ranking: string | undefined;
  onRanking: (ranking: string) => void;
};

/** What the library does not have: first what is popular, then what is new. */
export function NewPacks({ list, onList, ranking, onRanking, from, pack, onPack, ...others }: NewPacksProps) {
  const rankings = usePackRankings();
  const nameOf = useSiteNames();
  const popular = [...Map.groupBy(rankings.data?.results ?? [], ({ path }) => siteOf(path))].map(([site, all]) => {
    // What is popular now moves more than what always was.
    const ofSite = all.toSorted((a, b) => (a.periodDays || Infinity) - (b.periodDays || Infinity));
    const chosen = (ofSite.find(({ path }) => path === ranking) ?? ofSite[0])?.path ?? "";
    const options = ofSite.map((each) => ({ value: each.path, name: periodName(each) }));
    return {
      id: site,
      source: chosen,
      name: "Popular",
      note: `on ${nameOf(site)}`,
      tools: options.length > 1 && (
        <Segments label="Popular when" options={options} value={chosen} onChange={onRanking} />
      ),
    };
  });
  const lists = [...popular, { id: NEW, source: NEW, name: "New" }];
  const openedIn = (id: string): Opened => ({
    ...others,
    pack: from === id ? pack : undefined,
    onPack: (next) => onPack(next, id),
  });
  const open = lists.find(({ id }) => id === list);
  if (open) return <WholeList key={open.source} {...open} {...openedIn(open.id)} />;
  return (
    <>
      <Unreachable sites={rankings.data?.unreachable ?? []} read={rankings.data?.results ?? []} />
      {rankings.error && <ErrorNotice error={rankings.error} />}
      <ListBox>
        {rankings.isPending && <Loading />}
        {lists.map(({ id, ...each }) => (
          <FirstOf key={id} {...each} onAll={() => onList(id)} {...openedIn(id)} />
        ))}
      </ListBox>
    </>
  );
}

type ListProps = Opened & {
  /** The path of a ranking, or `new`. */
  source: string;
  name: string;
  note?: string;
  tools?: ReactNode;
};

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

function FirstOf({ source, name, note, tools, onAll, ...opened }: ListProps & { onAll: () => void }) {
  const { data, error } = useNewPacks(source);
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
    <Few {...heading} total={first.totalSize}>
      {missing}
      {first.totalSize === 0 && (
        <p className="border-b p-3 text-muted-foreground">The library has all of these packs.</p>
      )}
      <PackOffers offers={first.offers.slice(0, FEW)} {...opened} />
    </Few>
  );
}

function WholeList({ source, name, note, tools, ...opened }: ListProps) {
  const packs = useNewPacks(source);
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
      {packs.data && offers.length === 0 && <Notice title="Nothing new">The library has all of these packs.</Notice>}
      {offers.length > 0 && (
        <ListBox>
          <PackOffers offers={offers} {...opened} />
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
