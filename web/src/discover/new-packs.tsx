import { FEW, Few } from "@/components/few";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { siteOf } from "@/discover/offer";
import { type Opened, PackOffers } from "@/discover/release-rows";
import { Unreachable } from "@/discover/unreachable";
import { NEW, useNewPacks, usePackRankings, useSiteNames } from "@/discover/use-releases";

type NewPacksProps = Omit<Opened, "onPack"> & {
  /** The list in which `pack` is open. */
  from: string | undefined;
  onPack: (pack: string | undefined, from: string) => void;
  /** The list that shows whole: the path of a ranking, or `new`. */
  list: string | undefined;
  onList: (list: string) => void;
};

/** What the library does not have: first what is popular, then what is new. */
export function NewPacks({ list, onList, from, pack, onPack, ...others }: NewPacksProps) {
  const rankings = usePackRankings();
  const nameOf = useSiteNames();
  const lists = [
    ...(rankings.data?.results ?? []).map(({ path, displayName }) => ({
      id: path,
      name: displayName,
      note: nameOf(siteOf(path)),
    })),
    { id: NEW, name: "New packs", note: "all sites" },
  ];
  const openedIn = (id: string): Opened => ({
    ...others,
    pack: from === id ? pack : undefined,
    onPack: (next) => onPack(next, id),
  });
  const open = lists.find(({ id }) => id === list);
  if (open) return <WholeList key={open.id} {...open} {...openedIn(open.id)} />;
  return (
    <>
      <Unreachable sites={rankings.data?.unreachable ?? []} />
      {rankings.error && <ErrorNotice error={rankings.error} />}
      <ListBox>
        {rankings.isPending && <Loading />}
        {lists.map((each) => (
          <FirstOf key={each.id} {...each} onAll={() => onList(each.id)} {...openedIn(each.id)} />
        ))}
      </ListBox>
    </>
  );
}

type ListProps = Opened & { id: string; name: string; note: string };

function FirstOf({ id, name, note, onAll, ...opened }: ListProps & { onAll: () => void }) {
  const { data, error } = useNewPacks(id);
  const [first] = data?.pages ?? [];
  if (error) return <ErrorNotice error={error} />;
  // A site can take some seconds, and the other lists do not wait for it.
  if (!first)
    return (
      <Few name={name} note={note} total={1} onAll={onAll}>
        <Loading />
      </Few>
    );
  return (
    <Few name={name} note={note} total={first.totalSize} onAll={onAll}>
      <PackOffers offers={first.offers.slice(0, FEW)} {...opened} />
    </Few>
  );
}

function WholeList({ id, name, note, ...opened }: ListProps) {
  const packs = useNewPacks(id);
  const offers = packs.data?.pages.flatMap((page) => page.offers) ?? [];
  return (
    <>
      <h2 className="font-display text-base">
        {name} <span className="ml-2 text-sm text-muted-foreground">{note}</span>
      </h2>
      <Unreachable sites={packs.data?.pages[0]?.unreachable ?? []} />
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
