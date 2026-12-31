import { isFieldSet } from "@bufbuild/protobuf";
import type { ReactNode } from "react";

import { counted } from "@/components/counted";
import { LevelBars } from "@/components/level-bars";
import { PacksLink, StepArtistLinks, Tag } from "@/components/pack-row";
import { WeeklyLine } from "@/components/weekly-line";
import { dayText, scoreText } from "@/discover/format";
import { useNames } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import { type RankingEntry, RankingEntrySchema } from "@/gen/api/grooverr/v1/ranking_entry_pb";

/** If there is something to say about it. */
export function hasFacts({ publishTime, event, stepArtists, tags, levels, rankingEntries }: Publication): boolean {
  return Boolean(publishTime || event) || [stepArtists, tags, levels, rankingEntries].some(({ length }) => length > 0);
}

/** What the sites know about a pack. What none of them says has no place here. */
export function PublicationFacts({ publication }: { publication: Publication }) {
  const { publishTime, event, stepArtists, tags, levels, rankingEntries } = publication;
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
      {/* The numbers of two top lists cannot be added. */}
      {rankingEntries.map((entry) => (
        <Fact key={entry.path} name={names.list(entry.path.replace(/\/entries\/.*/, ""))}>
          <span className="flex flex-wrap items-center gap-x-3 tabular-nums">
            {entryText(entry)}
            <span className="w-28">
              <WeeklyLine label="Players each week" values={entry.weeklyPlayerCounts} />
            </span>
          </span>
        </Fact>
      ))}
    </dl>
  );
}

/** Such as `Place 3 · 905 plays · 129 players`. */
function entryText(entry: RankingEntry): string {
  const { playCount, playerCount, score } = RankingEntrySchema.field;
  return [
    `Place ${entry.position}`,
    isFieldSet(entry, playCount) && counted(entry.playCount, "play"),
    isFieldSet(entry, playerCount) && counted(entry.playerCount, "player"),
    isFieldSet(entry, score) && `score ${scoreText(entry.score)}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="contents">
      <dt className="text-muted-foreground">{name}</dt>
      <dd className="min-w-0">{children}</dd>
    </div>
  );
}
