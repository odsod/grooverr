import { useQuery } from "@connectrpc/connect-query";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { ChevronDownIcon, ChevronUpIcon, PauseIcon, PlayIcon, PlusIcon, XIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

import { quote } from "@/api/filter";
import { ChartRadar } from "@/charts/chart-radar";
import { formatBpm, formatLength, formatMean, formatMovement, UNKNOWN } from "@/charts/format";
import { MovementHint } from "@/charts/movement-hint";
import { SongCopies } from "@/charts/song-copies";
import { HeartButton } from "@/components/heart-button";
import { LevelChoice } from "@/components/level-choice";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { packOf } from "@/discover/format";
import { usePublicationsOfSong } from "@/discover/use-catalogue";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { LibraryMenu } from "@/library/library-menu";
import type { Opened } from "@/songs/open-search";
import { SongSync } from "@/sync/song-sync";
import { useCheckInterval } from "@/sync/use-sync";

type ChartDetailsProps = {
  path: string;
  /** The song that it is open for. Not set until it is known. */
  ofSong: string | undefined;
  isPlaying: boolean;
  onPlay: () => void;
  heart: boolean;
  onHeart: ((chart: Chart, on: boolean) => void) | undefined;
  onAdd: (song: Song, chart: Chart) => void;
  onOpen: (chart: string) => void;
  onOpenCopy: (copy: Opened) => void;
  onClose: () => void;
};

/** Reads the open chart, its song, and the other charts of the song. */
export function ChartDetails({ path, ofSong: song, onOpenCopy, onClose, ...rest }: ChartDetailsProps) {
  // Here and not in the card, so that it stays when a person compares the levels of a song.
  const [isWhole, setIsWhole] = useState(false);
  const chart = useQuery(ChartService.method.getChart, { path });
  const enabled = song !== undefined;
  const interval = useCheckInterval();
  const { data: songData } = useQuery(
    SongService.method.getSong,
    { path: song ?? "" },
    { enabled, refetchInterval: ({ state }) => interval(state.data && [state.data]) },
  );
  // A level means something else in doubles, so the other charts are of the same kind.
  const stepsType = StepsType[chart.data?.stepsType ?? StepsType.DANCE_SINGLE];
  const filter = `in_song(${quote(song ?? "")}) && steps_type == "${stepsType}"`;
  const { data: others } = useQuery(ChartService.method.listCharts, { filter, orderBy: "level" }, { enabled });
  if (chart.error)
    return (
      <ErrorNotice
        error={chart.error}
        action={
          <Button variant="outline" onClick={onClose}>
            Close
          </Button>
        }
      />
    );
  if (!chart.data) return <div className="h-28 animate-pulse md:h-48 rounded-lg bg-muted" />;
  return (
    <ChartCard
      chart={chart.data}
      song={songData}
      others={others?.results ?? []}
      onClose={onClose}
      isWhole={isWhole}
      onWhole={setIsWhole}
      copies={songData && <SongCopies song={songData} chart={chart.data} onOpen={onOpenCopy} />}
      sync={songData && <SongSync key={songData.path} song={songData} />}
      menu={songData && <LibraryMenu of={{ song: songData }} onDeleted={onClose} />}
      {...rest}
    />
  );
}

/** The other packs of the catalogue that have a chart of this song, without those of its copies. */
function FoundIn({ song }: { song: Song }) {
  const packs = [song.path, ...song.copySongs].map(packOf);
  const others = usePublicationsOfSong(song.path).filter(({ pack }) => !packs.includes(pack));
  if (others.length === 0) return null;
  return (
    <div className="contents">
      <dt className="text-muted-foreground">Found in</dt>
      <dd className="grid justify-items-end gap-1 text-right">
        {others.map(({ path, displayName }) => (
          <Link
            key={path}
            to="/discover"
            search={{ q: displayName, show: "packs", pack: path }}
            className="rounded-sm text-primary wrap-anywhere outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
          >
            {displayName}
          </Link>
        ))}
      </dd>
    </div>
  );
}

type ChartCardProps = Omit<ChartDetailsProps, "path" | "ofSong" | "onOpenCopy"> & {
  chart: Chart;
  /** Not there while it is read. */
  song: Song | undefined;
  /** All charts of the song, with this one. */
  others: Chart[];
  /** On a phone, the banner and the numbers show only then, so that the list keeps its place. */
  isWhole: boolean;
  onWhole: (isWhole: boolean) => void;
  /** The same song in other packs. */
  copies: ReactNode;
  /** If the song is in time with its music. */
  sync: ReactNode;
  /** What concerns the whole song. */
  menu: ReactNode;
};

/** One chart: its banner, the other levels of the song, and its numbers. */
export function ChartCard(props: ChartCardProps) {
  const {
    chart,
    song,
    others,
    isPlaying,
    onPlay,
    heart,
    onHeart,
    onAdd,
    onOpen,
    onClose,
    isWhole,
    onWhole,
    copies,
    sync,
    menu,
  } = props;
  const { stats } = chart;
  // The chart says only how its first song is called.
  const { displayName, artist } = song ?? chart;
  const levels = others.flatMap((other) => {
    const steps = other.steps.find(({ song: path }) => path === song?.path) ?? other.steps[0];
    return steps ? [{ chart: other.path, difficulty: steps.difficulty, level: steps.level }] : [];
  });
  const facts = [
    ["Pack", song?.packDisplayName],
    ["BPM", formatBpm(chart)],
    ["Length", formatLength(chart)],
    ["Steps", stats?.stepCount],
    ["Jumps", stats?.jumpCount],
    ["Hands", stats?.handCount],
    ["Holds", stats?.holdCount],
    ["Average notes per second", formatMean(chart)],
    ["Peak notes per second", stats?.peakNotesPerSecond.toFixed(1)],
  ] as const;
  return (
    <section aria-label={displayName} className="grid gap-3 rounded-lg border bg-card p-3 text-card-foreground">
      <div
        className={cn(
          "grid h-24 place-items-center overflow-hidden rounded-md bg-muted md:aspect-[418/164] md:h-auto",
          !isWhole && "max-md:hidden",
        )}
      >
        {song?.bannerUrl ? (
          <img src={song.bannerUrl} alt="" className="size-full object-cover" />
        ) : (
          <span className="px-4 text-center font-title text-lg">{displayName}</span>
        )}
      </div>
      <div className="flex items-start gap-1">
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-xl wrap-anywhere">{displayName}</h2>
          <p className="text-muted-foreground">{artist}</p>
        </div>
        <Button size="icon" aria-label={isPlaying ? "Pause this chart" : "Play this chart"} onClick={onPlay}>
          {isPlaying ? <PauseIcon /> : <PlayIcon />}
        </Button>
        {onHeart && <HeartButton on={heart} name="this chart" onClick={() => onHeart(chart, !heart)} />}
        {song && (
          <Button
            variant="ghost"
            size="icon"
            aria-label="Add to a playlist or a course"
            title="Add to a playlist or a course"
            className="text-muted-foreground"
            onClick={() => onAdd(song, chart)}
          >
            <PlusIcon />
          </Button>
        )}
        {menu}
        <Button variant="ghost" size="icon" aria-label="Close the chart" onClick={onClose}>
          <XIcon />
        </Button>
      </div>
      <div className="flex items-start gap-1">
        <div className="flex-1">
          <LevelChoice levels={levels} chosen={chart.path} onChoose={onOpen} />
        </div>
        <Button
          variant="ghost"
          aria-expanded={isWhole}
          className="text-muted-foreground md:hidden"
          onClick={() => onWhole(!isWhole)}
        >
          {isWhole ? "Less" : "More"}
          {isWhole ? <ChevronDownIcon /> : <ChevronUpIcon />}
        </Button>
      </div>
      <div className={cn(!isWhole && "max-md:hidden")}>
        <ChartRadar chart={chart} />
      </div>
      <dl className={cn("grid grid-cols-[auto_1fr] gap-x-4 gap-y-1", !isWhole && "max-md:hidden")}>
        <div className="contents">
          <dt className="text-muted-foreground">
            Plays like <MovementHint />
          </dt>
          <dd className="text-right tabular-nums">{formatMovement(chart)}</dd>
        </div>
        {facts.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="text-right wrap-anywhere tabular-nums">{value ?? UNKNOWN}</dd>
          </div>
        ))}
        {song && <FoundIn song={song} />}
      </dl>
      <div className={cn("grid gap-3 empty:hidden", !isWhole && "max-md:hidden")}>
        {copies}
        {sync}
      </div>
    </section>
  );
}
