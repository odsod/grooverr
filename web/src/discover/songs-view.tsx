import { Notice } from "@/components/notice";
import { ListBox } from "@/components/page";
import { siteOf } from "@/discover/format";
import { OrderChoice } from "@/discover/order-choice";
import { type OpenedSong, PublicationSongs } from "@/discover/publication-songs";
import { songFilter } from "@/discover/search";
import { Indexer_Provides } from "@/gen/api/grooverr/v1/indexer_pb";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";
import { useSites } from "@/settings/use-sites";

type SongsViewProps = {
  /** Those of songs. */
  rankings: Ranking[];
  ranking: string | undefined;
  site: string | undefined;
  onRanking: (ranking: string) => void;
  opened: OpenedSong;
};

/** Popular songs that the library does not have. */
export function SongsView({ rankings, ranking, site, onRanking, opened }: SongsViewProps) {
  const { data: sites = [] } = useSites();
  // One of a site without files has songs that nobody can get.
  const withFiles = rankings.filter(({ path }) =>
    sites.some((each) => each.path === siteOf(path) && each.provides.includes(Indexer_Provides.RELEASES)),
  );
  const chosen = withFiles.find(({ path }) => path === ranking) ?? withFiles[0];
  if (!chosen) return <Notice title="No popular songs">No site that is on has a list of popular songs.</Notice>;
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <OrderChoice rankings={withFiles} value={chosen.path} onChange={onRanking} />
        <p className="text-muted-foreground">{chosen.description}</p>
      </div>
      <ListBox key={chosen.path}>
        <PublicationSongs
          filter={songFilter(chosen.path, site)}
          ranking={chosen.path}
          empty="The library has all that is in this list."
          opened={opened}
        />
      </ListBox>
    </>
  );
}
