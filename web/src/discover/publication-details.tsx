import { isFieldSet } from "@bufbuild/protobuf";
import { ExternalLinkIcon } from "lucide-react";
import { useState } from "react";

import { UNKNOWN } from "@/charts/format";
import { counted } from "@/components/counted";
import { Fold } from "@/components/fold";
import { ErrorNotice } from "@/components/notice";
import { dayText, siteOf, sizeText } from "@/discover/format";
import { Listed, moreOf } from "@/discover/listed";
import { PublicationFacts } from "@/discover/publication-facts";
import { type OpenedSong, PublicationSongs } from "@/discover/publication-songs";
import { Unreachable } from "@/discover/unreachable";
import {
  useCatalogue,
  usePublicationStats,
  useRelease,
  useSiteNames,
  useSongsInPublication,
  useSongsOf,
} from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import {
  type PublicationStats_Chart,
  PublicationStats_ChartSchema,
  type PublicationStats_IndexerStats,
} from "@/gen/api/grooverr/v1/publication_stats_pb";
import { ReleaseSchema } from "@/gen/api/grooverr/v1/release_pb";

type PublicationDetailsProps = { publication: Publication; opened: OpenedSong };

/** An opened pack: what the sites know, what is played, and its songs. */
export function PublicationDetails({ publication, opened }: PublicationDetailsProps) {
  return (
    <>
      <div className="grid gap-x-8 gap-y-3 border-b p-3 @3xl:grid-cols-2">
        <PublicationFacts publication={publication} />
        <ul aria-label="Sites" className="grid content-start gap-1">
          {publication.releases.map((release) => (
            <SiteLine key={release} release={release} />
          ))}
        </ul>
      </div>
      <InLibrary publication={publication} />
      <Plays publication={publication.path} />
      <Songs publication={publication} opened={opened} />
    </>
  );
}

function Songs({ publication, opened }: PublicationDetailsProps) {
  const list = useSongsOf(publication.path);
  const pages = list.data?.pages ?? [];
  const unreachable = pages[0]?.unreachable ?? [];
  return (
    <>
      {unreachable.length > 0 && (
        <div className="border-b p-3">
          <Unreachable sites={unreachable} />
        </div>
      )}
      <Listed list={list} empty="No site says which songs are in this pack.">
        <PublicationSongs
          pages={pages.map(({ results }) => results)}
          publication={publication}
          opened={opened}
          onMore={moreOf(list)}
        />
      </Listed>
    </>
  );
}

/** Songs of the library that have a chart of this pack, if the library does not have the pack itself. */
function InLibrary({ publication }: { publication: Publication }) {
  const own = publication.pack !== "";
  const count = useSongsInPublication(publication.path, !own);
  if (own || count === 0) return null;
  return <p className="border-b p-3 text-muted-foreground">You have {counted(count, "song")} of it.</p>;
}

/** What one site offers of it. */
function SiteLine({ release: path }: { release: string }) {
  const { data: release } = useRelease(path);
  const nameOf = useSiteNames();
  const { down } = useCatalogue();
  const site = siteOf(path);
  const { publishTime, readTime, pageUrl } = release ?? {};
  const facts = release && [
    isFieldSet(release, ReleaseSchema.field.sizeBytes) ? sizeText(release.sizeBytes) : "size not known",
    publishTime && dayText(publishTime),
    down.includes(site) && readTime && `as it was on ${dayText(readTime)}`,
  ];
  return (
    <li className="flex flex-wrap items-baseline gap-x-3 tabular-nums">
      {pageUrl ? (
        <a
          href={pageUrl}
          target="_blank"
          rel="noreferrer"
          className="inline-flex items-center gap-1 text-primary outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
        >
          {nameOf(site)}
          <ExternalLinkIcon className="size-3" />
        </a>
      ) : (
        nameOf(site)
      )}
      <span className="text-muted-foreground">{facts?.filter(Boolean).join(" · ")}</span>
    </li>
  );
}

/** What people play in it now. The place is there from the start, so that the songs below do not move. */
function Plays({ publication }: { publication: string }) {
  const { data, error } = usePublicationStats(publication);
  if (error) return <ErrorNotice error={error} />;
  if (data && data.indexerStats.length > 0)
    return data.indexerStats.map((stats) => <SitePlays key={stats.indexer} stats={stats} />);
  return (
    <div className="flex min-h-9 items-center border-b px-3 text-muted-foreground">
      {!data && <span className="animate-pulse">Counting the plays…</span>}
      {data && data.unreachable.length === 0 && "No site counts the plays of this pack."}
      {data && <Unreachable sites={data.unreachable} />}
    </div>
  );
}

function SitePlays({ stats: { indexer, startTime, charts } }: { stats: PublicationStats_IndexerStats }) {
  const [isOpen, setIsOpen] = useState(false);
  const nameOf = useSiteNames();
  return (
    <Fold
      name={`Plays on ${nameOf(indexer)}`}
      note={startTime ? `since ${dayText(startTime)}` : counted(charts.length, "chart")}
      isOpen={isOpen}
      onToggle={() => setIsOpen(!isOpen)}
    >
      {charts.map((chart) => (
        <ChartPlays key={chart.chart || chart.unresolvedChart} chart={chart} />
      ))}
    </Fold>
  );
}

function ChartPlays({ chart }: { chart: PublicationStats_Chart }) {
  const hasLevel = isFieldSet(chart, PublicationStats_ChartSchema.field.level);
  return (
    <li className="flex items-center gap-3 border-b px-3 py-1.5 tabular-nums @xl:pl-9">
      <span className="min-w-0 flex-1 truncate font-medium">{chart.displayName}</span>
      <span className="text-muted-foreground">Level {hasLevel ? chart.level : UNKNOWN}</span>
      <span className="w-20 text-right">{counted(chart.playCount, "play")}</span>
      <span className="w-20 text-right text-muted-foreground">{counted(chart.playerCount, "player")}</span>
    </li>
  );
}
