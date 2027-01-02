import { createQueryOptions, useQuery, useTransport } from "@connectrpc/connect-query";
import { useQueries } from "@tanstack/react-query";

import { LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { copiesOf, type Copy, nearestChart } from "@/charts/copies";
import { LevelChip } from "@/components/level-chip";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import type { Opened } from "@/songs/open-search";

type SongCopiesProps = { song: Song; chart: Chart; onOpen: (next: Opened) => void };

/** Reads the same song in other packs of the library (ADR-0020). */
export function SongCopies({ song, chart, onOpen }: SongCopiesProps) {
  const transport = useTransport();
  const paths = [song.path, ...song.copySongs].map(quote).join(", ");
  const enabled = song.copySongs.length > 0;
  const { data: charts } = useQuery(
    ChartService.method.listCharts,
    { filter: `steps.exists(s, s.song in [${paths}])`, maxPageSize: LARGEST_PAGE },
    { enabled },
  );
  const songs = useQueries({
    queries: song.copySongs.map((path) => createQueryOptions(SongService.method.getSong, { path }, { transport })),
  }).flatMap(({ data }) => data ?? []);
  // All at once, so that the list does not jump.
  if (!enabled || !charts || songs.length < song.copySongs.length) return null;
  return (
    <SongCopiesCard copies={copiesOf(song, songs, charts.results, chart.stepsType)} chart={chart} onOpen={onOpen} />
  );
}

type SongCopiesCardProps = { copies: Copy[]; chart: Chart; onOpen: (next: Opened) => void };

/** Each copy as a small song: its pack, its levels, and what else differs. A level that the open song has too is faint. */
export function SongCopiesCard({ copies, chart, onOpen }: SongCopiesCardProps) {
  return (
    <section aria-label="Copies in other packs" className="grid gap-2 border-t pt-3">
      <h3 className="text-muted-foreground">Copies in other packs</h3>
      <ul className="grid gap-2">
        {copies.map((copy) => (
          <li key={copy.song.path}>
            <button
              type="button"
              onClick={() => onOpen({ chart: nearestChart(copy, chart)?.path, song: copy.song.path })}
              className="grid w-full cursor-pointer gap-1.5 rounded-md border p-2 text-left outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring"
            >
              <span className="text-primary wrap-anywhere">{copy.song.packDisplayName}</span>
              <span className="flex flex-wrap gap-1 empty:hidden">
                {copy.levels.map(({ path, difficulty, level, isSame }) => (
                  <LevelChip
                    key={`${path} ${difficulty}`}
                    difficulty={difficulty}
                    level={level}
                    isFaint={isSame}
                    className="h-5 w-10 text-base"
                  />
                ))}
              </span>
              {copy.text && <span className="text-xs text-muted-foreground">{copy.text}</span>}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
