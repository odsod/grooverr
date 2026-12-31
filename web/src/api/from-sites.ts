import type { Query } from "@tanstack/react-query";

import { EventService } from "@/gen/api/grooverr/v1/event_service_pb";
import { PublicationService } from "@/gen/api/grooverr/v1/publication_service_pb";
import { PublicationSongService } from "@/gen/api/grooverr/v1/publication_song_service_pb";
import { RankingEntryService } from "@/gen/api/grooverr/v1/ranking_entry_service_pb";
import { RankingService } from "@/gen/api/grooverr/v1/ranking_service_pb";
import { ReleaseService } from "@/gen/api/grooverr/v1/release_service_pb";
import { StepArtistService } from "@/gen/api/grooverr/v1/step_artist_service_pb";

const SERVICES = [
  PublicationService,
  PublicationSongService,
  RankingService,
  RankingEntryService,
  ReleaseService,
  EventService,
  StepArtistService,
].map(({ typeName }) => typeName);

/** What Grooverr reads again and again until it has read all sites. The other calls can ask a site. */
const CATALOGUE = ["ListPublications", "ListRankings", "ListEvents"];

/** The service and the method of a query, from the key that connect-query gives it. */
function callOf({ queryKey: [, call] }: Pick<Query, "queryKey">) {
  if (typeof call !== "object" || call === null) return undefined;
  const service = "serviceName" in call ? call.serviceName : undefined;
  const method = "methodName" in call ? call.methodName : undefined;
  return typeof service === "string" && typeof method === "string" ? { service, method } : undefined;
}

/** If an answer comes from what the sites say, and not from the library. */
export function isFromSites(query: Pick<Query, "queryKey">): boolean {
  return SERVICES.includes(callOf(query)?.service ?? "");
}

/** Without the preview, because a new answer would start the music again. */
export function isReadAgain(query: Pick<Query, "queryKey">): boolean {
  return isFromSites(query) && callOf(query)?.method !== "GetReleasePreview";
}

export function isCatalogue(query: Pick<Query, "queryKey">): boolean {
  return isFromSites(query) && CATALOGUE.includes(callOf(query)?.method ?? "");
}
