import { Link } from "@tanstack/react-router";
import { cn } from "cn";

import { quote } from "@/api/filter";
import { UNKNOWN } from "@/charts/format";
import { ListSection } from "@/components/list-section";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { DelayedInput } from "@/components/ui/delayed-input";
import { OrderChoice } from "@/discover/order-choice";
import { scoreText } from "@/discover/popularity";
import { OPEN, type Opened, PublicationList, ShowMore } from "@/discover/publication-list";
import { useFoundStepArtists, useRankingEntries, useStepArtist } from "@/discover/use-catalogue";
import type { RankingEntry } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";

type StepArtistsViewProps = {
  /** Those of step artists. */
  rankings: Ranking[];
  ranking: string | undefined;
  onRanking: (ranking: string) => void;
  /** The words of the search. */
  name: string;
  onName: (name: string | undefined) => void;
};

/** Step artists in the order of a ranking. A search also finds those that are in no ranking, and those with another name. */
export function StepArtistsView({ rankings, ranking, onRanking, name, onName }: StepArtistsViewProps) {
  const chosen = rankings.find(({ path }) => path === ranking) ?? rankings[0];
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <DelayedInput
          type="search"
          aria-label="Search step artists"
          placeholder="Name of a step artist"
          defaultValue={name}
          onChange={(next) => onName(next.trim() || undefined)}
          className="w-full md:w-64"
        />
        {chosen && <OrderChoice rankings={rankings} value={chosen.path} onChange={onRanking} />}
      </div>
      {chosen && name === "" ? (
        <Ranked key={chosen.path} ranking={chosen.path} />
      ) : (
        <Found name={name} ranking={chosen?.path} />
      )}
    </>
  );
}

function Ranked({ ranking }: { ranking: string }) {
  const list = useRankingEntries(ranking);
  if (list.error) return <ErrorNotice error={list.error} />;
  if (!list.data) return <Loading />;
  const entries = list.data.pages.flatMap(({ results }) => results);
  return (
    <StepArtistTable
      rows={entries.map((entry) => ({ path: entry.stepArtist, name: entry.displayName, aliases: [], entry }))}
    >
      {list.hasNextPage && <ShowMore isBusy={list.isFetchingNextPage} onMore={() => void list.fetchNextPage()} />}
    </StepArtistTable>
  );
}

/** One page of them, because more letters find fewer. */
function Found({ name, ranking }: { name: string; ranking: string | undefined }) {
  const { data, error } = useFoundStepArtists(name);
  const artists = data?.results ?? [];
  const ranked = useRankingEntries(
    ranking,
    artists.map(({ path }) => path),
  );
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  if (artists.length === 0) return <Notice title="No step artist">No site names somebody with these words.</Notice>;
  const entries = ranked.data?.pages.flatMap(({ results }) => results) ?? [];
  const rows = artists
    .map(({ path, displayName, knownAliases }) => ({
      path,
      name: displayName,
      aliases: knownAliases,
      entry: entries.find(({ stepArtist }) => stepArtist === path),
    }))
    .toSorted((a, b) => (a.entry?.position ?? Infinity) - (b.entry?.position ?? Infinity) || 0);
  return <StepArtistTable rows={rows} />;
}

type Row = {
  /** Empty if the site names somebody who is no step artist for Grooverr. */
  path: string;
  name: string;
  aliases: string[];
  entry: RankingEntry | undefined;
};

function StepArtistTable({ rows, children }: { rows: Row[]; children?: React.ReactNode }) {
  return (
    <ListBox>
      <table className="w-full tabular-nums">
        <thead className="text-left text-xs text-muted-foreground">
          <tr className="border-b">
            <th className="w-14 px-3 py-1 text-right font-normal">Place</th>
            <th className="px-3 py-1 font-normal">Name</th>
            <th className="px-3 py-1 text-right font-normal">Score</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ path, name, aliases, entry }) => (
            <tr key={entry?.path ?? path} className="relative h-11 border-b hover:bg-muted">
              <td className="px-3 text-right text-muted-foreground">{entry?.position ?? UNKNOWN}</td>
              <td className="px-3 font-medium wrap-anywhere">
                {path === "" ? (
                  name
                ) : (
                  <Link to="/discover" search={{ view: "artists", artist: path }} className={cn(OPEN, "block")}>
                    {name}
                  </Link>
                )}
                {aliases.length > 0 && (
                  <span className="block text-xs font-normal text-muted-foreground">also {aliases.join(", ")}</span>
                )}
              </td>
              <td className="px-3 text-right">{entry && entry.score > 0 ? scoreText(entry.score) : UNKNOWN}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {children}
    </ListBox>
  );
}

/** What there is by one step artist: the packs that are theirs, then those with only some of their songs. */
export function StepArtistPacks({ path, ...opened }: Opened & { path: string }) {
  const { data: artist, error } = useStepArtist(path);
  if (error) return <ErrorNotice error={error} />;
  const isTheirs = `${quote(path)} in step_artists`;
  return (
    <>
      <div className="flex flex-wrap items-baseline gap-x-4">
        <h2 className="font-display text-xl">{artist?.displayName}</h2>
        {artist && artist.knownAliases.length > 0 && (
          <p className="text-muted-foreground">also {artist.knownAliases.join(", ")}</p>
        )}
      </div>
      <ListBox key={path}>
        <ListSection name="Packs by them">
          <li>
            <PublicationList filter={isTheirs} empty="No site names them as the author of a pack." {...opened} />
          </li>
        </ListSection>
        {/* This asks a site, which looks for a part of a name. */}
        <ListSection name="Also in" note="Without songs made together with others">
          <li>
            <PublicationList
              filter={`has_songs_by(${quote(path)}) && !(${isTheirs})`}
              empty="No other pack is known."
              {...opened}
            />
          </li>
        </ListSection>
      </ListBox>
    </>
  );
}
