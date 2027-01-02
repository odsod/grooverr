import { cn } from "cn";
import { FlagIcon, HeartIcon, ListPlusIcon, XIcon } from "lucide-react";
import { use, useState } from "react";
import { createPortal } from "react-dom";

import { useHearts } from "@/charts/use-hearts";
import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { useChosenPlayer } from "@/players/player-menu";
import { PutOnPlaylist } from "@/playlists/add-many";
import { useCanChangeCourse, useCanMake } from "@/playlists/use-can-change";
import { BarPlace } from "@/selection/bar-place";
import { LevelStep } from "@/selection/level-step";
import { type Level, levelWithin, type Line } from "@/selection/lines";
import { PutInCourse } from "@/selection/put-in-course";
import type { OpenSearch } from "@/songs/open-search";
import { useOpenDifficulty } from "@/songs/use-open-difficulty";

type SelectionBarProps = {
  /** What is selected. */
  lines: Line[];
  what: "song" | "chart";
  /** The chart that is open. Its difficulty is the first choice. */
  open: OpenSearch;
  /** The levels that the list is filtered by. They come before that. */
  levels?: { min?: number | undefined; max?: number | undefined };
  onEnd: () => void;
};

/** What a person can do with all that is selected. */
export function SelectionBar({ lines, what, open, levels = {}, onEnd }: SelectionBarProps) {
  const place = use(BarPlace);
  const [dialog, setDialog] = useState<"playlist" | "hearts" | "course">();
  const close = () => setDialog(undefined);
  const songs = [...new Set(lines.map(({ song }) => song))];
  const canPlaylist = useCanMake()(useChosenPlayer());
  const canCourse = useCanChangeCourse()();
  const isNone = lines.length === 0;
  const openDifficulty = useOpenDifficulty(open);
  const startAt = (all: Level[]) => levelWithin(all, openDifficulty() ?? Difficulty.HARD, levels);
  const { hearts, error, change } = useHearts();
  // A song that cannot be read has no level.
  const canHeart = lines.map(withHeartable).filter((line) => line.levels.length > 0);
  // As in the game: one chart with a heart is enough for a song.
  const isLoved = canHeart.length > 0 && canHeart.every((line) => line.levels.some(({ chart }) => hearts?.has(chart)));
  const pressHeart = () => {
    const charts = canHeart.flatMap((line) => line.levels.map(({ chart }) => chart));
    if (isLoved) change?.({ paths: charts.filter((chart) => hearts?.has(chart)), on: false });
    else if (what === "chart") change?.({ paths: charts, on: true });
    else setDialog("hearts");
  };
  const [count, noun] = counted(lines.length, what).split(" ");
  if (!place) return null;
  return createPortal(
    <section
      aria-label="Selected"
      className="flex flex-wrap items-center gap-1 rounded-lg border border-ring bg-card p-2 pl-3 sm:gap-2 sm:pl-4"
    >
      {error && (
        <div className="w-full">
          <ErrorNotice error={error} />
        </div>
      )}
      <output className="min-w-0 flex-1 truncate font-display tabular-nums">
        {/* A phone has no room for the word, and for two of the icons. */}
        {count} <span className="max-sm:sr-only">{noun}</span>
      </output>
      {canPlaylist && (
        <Button variant="outline" disabled={isNone} className="max-sm:px-2" onClick={() => setDialog("playlist")}>
          <ListPlusIcon className="max-sm:hidden" />
          Playlist
        </Button>
      )}
      {change && (
        <Button
          variant="outline"
          disabled={canHeart.length === 0}
          aria-pressed={isLoved}
          className={cn("max-sm:px-2", isLoved && "text-heart hover:text-heart")}
          onClick={pressHeart}
        >
          <HeartIcon className={cn(isLoved && "fill-current")} />
          Heart
        </Button>
      )}
      {canCourse && (
        <Button variant="outline" disabled={isNone} className="max-sm:px-2" onClick={() => setDialog("course")}>
          <FlagIcon className="max-sm:hidden" />
          Course
        </Button>
      )}
      <Button variant="ghost" size="icon" aria-label="Stop selecting" title="Stop selecting" onClick={onEnd}>
        <XIcon />
      </Button>
      <Dialog open={dialog === "playlist"} onOpenChange={close}>
        <PutOnPlaylist songs={songs} />
      </Dialog>
      <Dialog open={dialog === "course"} onOpenChange={close}>
        <PutInCourse lines={lines} hasLevels={what === "chart"} startAt={startAt} />
      </Dialog>
      <Dialog open={dialog === "hearts"} onOpenChange={close}>
        <DialogContent title={`Hearts for ${counted(canHeart.length, "song")}`}>
          <LevelStep
            lines={canHeart}
            startAt={startAt}
            canAll
            goName={(hearted) => `Give ${counted(hearted, "heart")}`}
            onGo={(picks) => {
              change?.({ paths: [...new Set(picks.map(({ chart }) => chart))], on: true });
              close();
            }}
            isPending={false}
            error={null}
            onBack={close}
            backName="Cancel"
          />
        </DialogContent>
      </Dialog>
    </section>,
    place,
  );
}

/** Only with the levels that can have a heart. The game has none on a chart that it cannot play. */
function withHeartable(line: Line): Line {
  return { ...line, levels: line.levels.filter(({ chart }) => !chart.includes("grooverr-")) };
}
