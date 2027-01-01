import { FEW } from "@/components/few";
import { ArtistList } from "@/discover/artist-list";
import { EventList } from "@/discover/event-list";
import { Listed, moreOf, totalOf } from "@/discover/listed";
import { Nothing } from "@/discover/nothing";
import { type Opened, PublicationList } from "@/discover/publication-list";
import { PublicationSongs } from "@/discover/publication-songs";
import { type DiscoverSearch, filterOf, type Kind, kindsOf, missingOf, orderOf } from "@/discover/search";
import { resultsOf, useEvents, useFoundSongs, usePublications, useStepArtists } from "@/discover/use-catalogue";

type Asked = {
  search: DiscoverSearch;
  /** The paths of the sites that are off. */
  off: string[];
};

/** The list of each kind, how many there are (not set until it is known), and the sites that could not say all. */
export function useKindLists({ search, off }: Asked) {
  const kinds = kindsOf(search);
  const orderBy = (kind: Kind) => orderOf(kind, search, off).orderBy;
  const events = useEvents(filterOf("events", search), orderBy("events"), kinds.includes("events"));
  const artists = useStepArtists(filterOf("artists", search), orderBy("artists"), kinds.includes("artists"));
  const packs = usePublications(filterOf("packs", search), orderBy("packs"), kinds.includes("packs"));
  const songs = useFoundSongs(filterOf("songs", search), orderBy("songs"), kinds.includes("songs"));
  const totals: Record<Kind, number | undefined> = {
    events: totalOf(events),
    artists: totalOf(artists),
    packs: totalOf(packs),
    songs: totalOf(songs),
  };
  // Words, and the songs of a step artist, ask the sites at once.
  const unreachable = [packs, songs].flatMap(({ data }) => data?.pages[0]?.unreachable ?? []);
  return { lists: { events, artists, packs, songs }, totals, unreachable };
}

type KindListProps = Asked & {
  kind: Kind;
  lists: ReturnType<typeof useKindLists>["lists"];
  /** Only the first few, without a way to more. */
  isShort: boolean;
  opened: Opened;
  onChange: (change: DiscoverSearch) => void;
};

/** What there is of one kind. */
export function KindList({ kind, lists, isShort, opened, ...props }: KindListProps) {
  const { search, off, onChange } = props;
  const order = orderOf(kind, search, off);
  const missing = missingOf(kind, off);
  const count = isShort ? FEW : undefined;
  const songs = lists.songs.data?.pages.map(({ results }) => results) ?? [];
  return (
    <Listed list={lists[kind]} isShort={isShort} empty={<Nothing kind={kind} search={search} onChange={onChange} />}>
      {kind === "events" && (
        <EventList
          events={resultsOf(lists.events.data).slice(0, count)}
          hasParts={!isShort && order.orderBy === undefined}
          missing={missing}
          orderBy={order.orderBy}
        />
      )}
      {kind === "artists" && (
        <ArtistList
          artists={resultsOf(lists.artists.data).slice(0, count)}
          hasAliases={search.q !== undefined}
          missing={missing}
          orderBy={order.orderBy}
        />
      )}
      {kind === "packs" && (
        <PublicationList
          publications={resultsOf(lists.packs.data).slice(0, count)}
          levels={search}
          missing={missing}
          orderBy={order.orderBy}
          opened={opened}
        />
      )}
      {kind === "songs" && (
        <PublicationSongs
          missing={missing}
          orderBy={order.orderBy}
          pages={isShort ? songs.slice(0, 1).map((page) => page.slice(0, FEW)) : songs}
          opened={opened}
          onMore={isShort ? undefined : moreOf(lists.songs)}
        />
      )}
    </Listed>
  );
}
