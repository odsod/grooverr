import { FEW } from "@/components/few";
import { ArtistList } from "@/discover/artist-list";
import { EventList } from "@/discover/event-list";
import { Listed, totalOf } from "@/discover/listed";
import { Nothing } from "@/discover/nothing";
import { type Opened, PublicationList } from "@/discover/publication-list";
import { PublicationSongs } from "@/discover/publication-songs";
import { type DiscoverSearch, filterOf, type Kind, kindsOf, listOf, orderOf } from "@/discover/search";
import { resultsOf, useEvents, useFoundSongs, usePublications, useStepArtists } from "@/discover/use-catalogue";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";

type Asked = { search: DiscoverSearch; rankings: Ranking[] };

/** The list of each kind, how many there are (not set until it is known), and the sites that could not say all. */
export function useKindLists({ search, rankings }: Asked) {
  const kinds = kindsOf(search, rankings);
  const ofArtists = listOf(search, "artists", rankings);
  const ofPacks = listOf(search, "packs", rankings);
  const ofSongs = listOf(search, "songs", rankings);
  const orderBy = (kind: Kind, ranking: Ranking | undefined) => orderOf(kind, search, ranking).orderBy;
  const events = useEvents(filterOf("events", search), orderBy("events", undefined), kinds.includes("events"));
  const artists = useStepArtists(
    filterOf("artists", search, ofArtists),
    orderBy("artists", ofArtists),
    kinds.includes("artists"),
  );
  const packs = usePublications(filterOf("packs", search, ofPacks), orderBy("packs", ofPacks), kinds.includes("packs"));
  const songs = useFoundSongs(filterOf("songs", search, ofSongs), orderBy("songs", ofSongs), kinds.includes("songs"));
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
  const { search, rankings } = props;
  const count = isShort ? FEW : undefined;
  const songs = lists.songs.data?.pages.map(({ results }) => results) ?? [];
  return (
    <Listed list={lists[kind]} isShort={isShort} empty={<Nothing kind={kind} {...props} />}>
      {kind === "events" && (
        <EventList
          events={resultsOf(lists.events.data).slice(0, count)}
          hasParts={!isShort && orderOf(kind, search, undefined).orderBy === undefined}
        />
      )}
      {kind === "artists" && (
        <ArtistList
          artists={resultsOf(lists.artists.data).slice(0, count)}
          hasAliases={search.q !== undefined}
          // Words leave some of a top list out.
          hasPlaces={search.q === undefined && orderOf(kind, search, listOf(search, kind, rankings)).value === "list"}
        />
      )}
      {kind === "packs" && (
        <PublicationList publications={resultsOf(lists.packs.data).slice(0, count)} levels={search} opened={opened} />
      )}
      {kind === "songs" && (
        <PublicationSongs
          pages={isShort ? songs.slice(0, 1).map((page) => page.slice(0, FEW)) : songs}
          opened={opened}
        />
      )}
    </Listed>
  );
}
