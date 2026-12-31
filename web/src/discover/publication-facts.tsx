import { isFieldSet } from "@bufbuild/protobuf";
import type { ReactNode } from "react";

import { counted } from "@/components/counted";
import { LevelBars } from "@/components/level-bars";
import { PacksLink, StepArtistLinks, Tag } from "@/components/pack-row";
import { WeeklyLine } from "@/components/weekly-line";
import { dayText, scoreText } from "@/discover/format";
import { useNames } from "@/discover/use-catalogue";
import { type Publication, PublicationSchema } from "@/gen/api/grooverr/v1/publication_pb";

/** If there is something to say about it. */
export function hasFacts(publication: Publication): boolean {
  const { publishTime, event, stepArtists, tags, levels } = publication;
  const texts = [event, stepArtists, tags, levels, arrowcloudText(publication), etternaText(publication)];
  return publishTime !== undefined || texts.some(({ length }) => length > 0);
}

/** What the sites know about a pack. What none of them says has no place here. */
export function PublicationFacts({ publication }: { publication: Publication }) {
  const { publishTime, event, stepArtists, tags, levels } = publication;
  const [arrowcloud, etterna] = [arrowcloudText(publication), etternaText(publication)];
  const names = useNames();
  return (
    <dl className="grid grid-cols-[auto_1fr] items-baseline gap-x-4 gap-y-1">
      {event !== "" && (
        <Fact name="Event">
          <PacksLink search={{ event }}>{names.event(event)}</PacksLink>
        </Fact>
      )}
      {stepArtists.length > 0 && (
        <Fact name="Steps by">
          <StepArtistLinks stepArtists={stepArtists.map((path) => ({ path, name: names.artist(path) }))} />
        </Fact>
      )}
      {publishTime && <Fact name="Published">{dayText(publishTime)}</Fact>}
      {tags.length > 0 && (
        <Fact name="Tags">
          <span className="flex flex-wrap gap-1">
            {tags.map((tag) => (
              <Tag key={tag}>{tag}</Tag>
            ))}
          </span>
        </Fact>
      )}
      {levels.length > 0 && (
        <Fact name="Levels">
          <span className="flex">
            <LevelBars levels={levels} />
          </span>
        </Fact>
      )}
      {arrowcloud !== "" && (
        <Fact name="ArrowCloud">
          <span className="flex flex-wrap items-center gap-x-3 tabular-nums">
            {arrowcloud}
            <span className="w-28">
              <WeeklyLine label="Players each week" values={publication.arrowcloudWeeklyPlayerCounts} />
            </span>
          </span>
        </Fact>
      )}
      {etterna !== "" && (
        <Fact name="Etterna Online">
          <span className="tabular-nums">{etterna}</span>
        </Fact>
      )}
    </dl>
  );
}

/** Such as `905 plays and 129 players this week · popularity 6,433.24`. Empty if the site does not know the pack. */
function arrowcloudText(publication: Publication): string {
  const { arrowcloudWeeklyPlayCount, arrowcloudWeeklyPlayerCount, arrowcloudPopularity } = PublicationSchema.field;
  const week = [
    isFieldSet(publication, arrowcloudWeeklyPlayCount) && counted(publication.arrowcloudWeeklyPlayCount, "play"),
    isFieldSet(publication, arrowcloudWeeklyPlayerCount) && counted(publication.arrowcloudWeeklyPlayerCount, "player"),
  ].filter(Boolean);
  return [
    week.length > 0 && `${week.join(" and ")} this week`,
    isFieldSet(publication, arrowcloudPopularity) && `popularity ${scoreText(publication.arrowcloudPopularity)}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

function etternaText(publication: Publication): string {
  const isKnown = isFieldSet(publication, PublicationSchema.field.etternaOnlinePlayCount);
  return isKnown ? counted(publication.etternaOnlinePlayCount, "play") : "";
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="contents">
      <dt className="text-muted-foreground">{name}</dt>
      <dd className="min-w-0">{children}</dd>
    </div>
  );
}
