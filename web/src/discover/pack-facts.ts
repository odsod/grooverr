import { create, isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { useQuery } from "@connectrpc/connect-query";

import { LARGEST_PAGE } from "@/api/all-pages";
import type { PackFacts } from "@/components/pack-row";
import { resultsOf, useEvents, useNames } from "@/discover/use-catalogue";
import { Event_State } from "@/gen/api/grooverr/v1/event_pb";
import { type Pack, Pack_View, PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import { type Publication, PublicationSchema } from "@/gen/api/grooverr/v1/publication_pb";
import type { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { songsOfStyle } from "@/library/use-library";

/** What the list of packs of the library does not have, because there the plays are those of this server. */
export const MISSING_IN_LIBRARY = [
  "arrowcloud_weekly_play_count",
  "arrowcloud_popularity",
  "etterna_online_play_count",
];

/** What only a pack of the library has. */
export const ONLY_IN_LIBRARY = ["banner_url", "play_count", "create_time"];

function numbersOf(publication: Publication): PackFacts["numbers"] {
  const { field } = PublicationSchema;
  const { arrowcloudWeeklyPlayCount: plays, arrowcloudWeeklyPlayerCount: players } = publication;
  return {
    ...(isFieldSet(publication, field.arrowcloudWeeklyPlayCount) && {
      plays: { value: plays, byWeek: publication.arrowcloudWeeklyPlayCounts },
    }),
    ...(isFieldSet(publication, field.arrowcloudWeeklyPlayerCount) && {
      players: { value: players, byWeek: publication.arrowcloudWeeklyPlayerCounts },
    }),
    ...(isFieldSet(publication, field.arrowcloudPopularity) && {
      popularity: { value: publication.arrowcloudPopularity },
    }),
    ...(isFieldSet(publication, field.etternaOnlinePlayCount) && {
      etternaPlays: { value: publication.etternaOnlinePlayCount },
    }),
  };
}

/** What a row says about a pack, in Discover and in Library. */
export function usePackFacts() {
  const names = useNames();
  const events = resultsOf(useEvents().data);
  const current = new Set(events.filter(({ state }) => state === Event_State.CURRENT).map(({ path }) => path));
  const eventOf = (path: string) =>
    path === "" ? undefined : { path, name: names.event(path), isOn: current.has(path) };

  /** What the sites know. Of `own`, a pack of the library that lacks some songs, only how many it has. */
  const ofPublication = (publication: Publication, own?: Pack): PackFacts => {
    const { songCount, sizeBytes } = PublicationSchema.field;
    const published = isFieldSet(publication, songCount) ? publication.songCount : undefined;
    return {
      name: publication.displayName,
      event: eventOf(publication.event),
      tags: publication.tags,
      stepArtists: publication.stepArtists.map((path) => ({ path, name: names.artist(path) })),
      songCount: own ? own.songCount : published,
      isIncomplete: own !== undefined,
      publishedSongCount: published,
      levels: publication.levels,
      numbers: numbersOf(publication),
      sizeBytes: isFieldSet(publication, sizeBytes) ? publication.sizeBytes : undefined,
      year: publication.publishTime && timestampDate(publication.publishTime).getFullYear(),
    };
  };

  /** The library has its own name, levels and number of songs. Of a whole pack, only the songs of the chosen style show. */
  const ofPack = (pack: Pack, publication: Publication | undefined, stepsType: StepsType): PackFacts => {
    const facts = ofPublication(publication ?? create(PublicationSchema));
    return {
      ...facts,
      name: pack.displayName,
      event: facts.event ?? eventOf(pack.event),
      tags: publication?.tags ?? pack.tags,
      songCount: pack.incomplete ? pack.songCount : songsOfStyle(pack, stepsType),
      isIncomplete: pack.incomplete,
      levels: pack.levels.filter((each) => each.stepsType === stepsType),
      year: facts.year ?? (pack.year || undefined),
      playCount: pack.playCount,
      createTime: pack.createTime,
      sizeBytes: isFieldSet(pack, PackSchema.field.sizeBytes) ? pack.sizeBytes : undefined,
    };
  };
  return { ofPublication, ofPack };
}

/** The packs of the library that lack some songs. Discover offers the rest of them. */
export function useIncompletePacks(): Pack[] {
  const request = { filter: "incomplete", view: Pack_View.FULL, maxPageSize: LARGEST_PAGE };
  return useQuery(PackService.method.listPacks, request).data?.results ?? [];
}
