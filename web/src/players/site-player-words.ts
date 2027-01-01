import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";

import { counted } from "@/components/counted";
import { type IndexerPlayer, IndexerPlayer_State, IndexerPlayerSchema } from "@/gen/api/grooverr/v1/indexer_player_pb";

/** Helps to tell two with one name apart, such as `1,234 plays, the last on 29 Dec 2026`. */
export function aboutText(player: IndexerPlayer): string {
  const { playCount, lastReceiveTime, regionCode } = player;
  const country = regionCode && new Intl.DisplayNames("en", { type: "region" }).of(regionCode);
  const last =
    lastReceiveTime &&
    `the last on ${timestampDate(lastReceiveTime).toLocaleDateString("en-GB", { dateStyle: "medium" })}`;
  return [isFieldSet(player, IndexerPlayerSchema.field.playCount) && counted(playCount, "play"), last, country]
    .filter(Boolean)
    .join(", ");
}

/** What Grooverr does with the plays of one that somebody chose. */
export function stateText({ state, problems, readTime }: IndexerPlayer): string {
  switch (state) {
    case IndexerPlayer_State.CREATING:
      return "Grooverr reads the plays now, the last ones first. This can take some minutes.";
    case IndexerPlayer_State.UPDATING:
      return "Grooverr looks for new plays now.";
    case IndexerPlayer_State.FAILED:
      return problems[0]?.message ?? "Grooverr cannot read the plays.";
    default:
      return readTime
        ? `Read ${timestampDate(readTime).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" })}`
        : "";
  }
}
