import { isFieldSet } from "@bufbuild/protobuf";

import { FEW } from "@/components/few";
import { ListSection } from "@/components/list-section";
import { eventAbout } from "@/discover/format";
import { LinkRow } from "@/discover/link-row";
import { Listed, totalOf } from "@/discover/listed";
import { Nothing } from "@/discover/nothing";
import { type Opened, PublicationList } from "@/discover/publication-list";
import { PublicationSongs } from "@/discover/publication-songs";
import { type DiscoverSearch, filterOf, type Kind, kindsOf, listOf, orderOf } from "@/discover/search";
import {
  resultsOf,
  useEvents,
  useFoundSongs,
  usePublications,
  useRankingEntries,
  useStepArtists,
} from "@/discover/use-catalogue";
import { type Event, Event_State, EventSchema } from "@/gen/api/grooverr/v1/event_pb";
import type { RankingEntry } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";
import type { StepArtist } from "@/gen/api/grooverr/v1/step_artist_pb";

type Asked = { search: DiscoverSearch; rankings: Ranking[] };

/** The list of each kind, how many there are (not set until it is known), and the sites that could not say all. */
export function useKindLists({ search, rankings }: Asked) {
  const kinds = kindsOf(search, rankings);
  const ofArtists = listOf(search, "artists", rankings);
  const ofPacks = listOf(search, "packs", rankings);
  const ofSongs = listOf(search, "songs", rankings);
  const orderBy = (kind: Kind, ranking: Ranking | undefined) => orderOf(kind, search, ranking).orderBy;
  const hasArtists = kinds.includes("artists");
  const events = useEvents(filterOf("events", search), kinds.includes("events"));
  const ranked = useRankingEntries(hasArtists ? ofArtists?.path : undefined);
  const named = useStepArtists(filterOf("artists", search), hasArtists && !ofArtists);
  const packs = usePublications(filterOf("packs", search, ofPacks), orderBy("packs", ofPacks), kinds.includes("packs"));
  const songs = useFoundSongs(filterOf("songs", search, ofSongs), orderBy("songs", ofSongs), kinds.includes("songs"));
  const artists = ofArtists ? ranked : named;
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
      {kind === "events" && <EventList events={resultsOf(lists.events.data)} isShort={isShort} />}
      {kind === "artists" && (
        <ul aria-label="Step artists">
          {resultsOf<RankingEntry | StepArtist>(lists.artists.data).slice(0, count).map(artistRow)}
        </ul>
      )}
      {kind === "packs" && (
        <PublicationList publications={resultsOf(lists.packs.data).slice(0, count)} levels={search} opened={opened} />
      )}
      {kind === "songs" && (
        <PublicationSongs
          pages={isShort ? songs.slice(0, 1).map((page) => page.slice(0, FEW)) : songs}
          ranking={listOf(search, "songs", rankings)}
          opened={opened}
        />
      )}
    </Listed>
  );
}

function EventList({ events, isShort }: { events: Event[]; isShort: boolean }) {
  if (isShort) return <ul aria-label="Events">{events.slice(0, FEW).map(eventRow)}</ul>;
  // What is on now, then what comes, then the others by year. The server has them in this order.
  return [...Map.groupBy(events, partOf)].map(([part, own]) => (
    <ListSection key={part} name={part} note={String(own.length)}>
      {own.map(eventRow)}
    </ListSection>
  ));
}

function eventRow(event: Event) {
  const { path, displayName } = event;
  return <LinkRow key={path} name={displayName} about={eventAbout(event)} search={{ event: path }} />;
}

function partOf(event: Event): string {
  if (event.state === Event_State.CURRENT) return "On now";
  if (event.state === Event_State.UPCOMING) return "To come";
  return isFieldSet(event, EventSchema.field.year) ? String(event.year) : "Year not known";
}

function artistRow(each: RankingEntry | StepArtist) {
  const { path, displayName } = each;
  if ("knownAliases" in each) {
    const about = each.knownAliases.length > 0 && `also ${each.knownAliases.join(", ")}`;
    return <LinkRow key={path} name={displayName} about={about} search={{ artist: path }} />;
  }
  // The site can name somebody who is no step artist for Grooverr.
  const search = each.stepArtist === "" ? undefined : { artist: each.stepArtist };
  return <LinkRow key={path} name={displayName} search={search} place={each.position} />;
}
