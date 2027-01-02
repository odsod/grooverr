import { useQuery } from "@connectrpc/connect-query";
import { createFileRoute, Link } from "@tanstack/react-router";
import { DatabaseIcon } from "lucide-react";
import { useMemo, useState } from "react";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { QuietChoice } from "@/components/quiet-choice";
import { Button } from "@/components/ui/button";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { NoPlayer } from "@/players/no-player";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { LevelChart } from "@/scores/level-chart";
import { PlayTable } from "@/scores/play-table";
import { findWins } from "@/scores/progress";
import { sourcesOf, useSourceName } from "@/scores/source";
import { useAllPlays } from "@/scores/use-all-plays";
import { type Opened, type OpenSearch, readOpenSearch } from "@/songs/open-search";

/** How many rows show at first. */
const ROWS = 200;

/** `level` is the one whose plays show, in singles or `doubles`. `source` is the path of the game or site that has them. Not set for all plays. */
type ScoresSearch = OpenSearch & {
  level?: number | undefined;
  doubles?: true | undefined;
  source?: string | undefined;
};

export const Route = createFileRoute("/_app/scores")({
  validateSearch: (search: Record<string, unknown>): ScoresSearch => ({
    ...readOpenSearch(search),
    ...(typeof search.level === "number" && { level: search.level }),
    ...(search.doubles === true && { doubles: true }),
    ...(typeof search.source === "string" && { source: search.source }),
  }),
  component: ScoresPage,
});

function ScoresPage() {
  const player = useChosenPlayer();
  if (player !== "") return <Scores key={player} player={player} />;
  return (
    <Page title="Scores" tools={<PlayerMenu />}>
      <Notice title="Whose scores?">
        <NoPlayer />
      </Notice>
    </Page>
  );
}

/** The plays of a player, the last first, and how many were passed at each level. */
function Scores({ player }: { player: string }) {
  const { chart, song, level, doubles, source } = Route.useSearch();
  const navigate = Route.useNavigate();
  const change = (next: ScoresSearch) => void navigate({ search: (old) => ({ ...old, ...next }), replace: true });
  const open = (next: Opened) => change(next);

  const stats = useQuery(PlayerService.method.getPlayerStats, { path: `${player}/stats` });
  const stepsType = doubles ? StepsType.DANCE_DOUBLE : StepsType.DANCE_SINGLE;
  const list = useAllPlays(player);
  const [count, setCount] = useState(ROWS);
  // The wins need all plays, also those of another level.
  const all = useMemo(() => findWins(list.data ?? []), [list.data]);
  const nameOf = useSourceName();
  const sources = [...new Set(all.flatMap(({ play }) => sourcesOf(play)))].toSorted();
  const plays = all.filter(
    ({ play }) =>
      (level === undefined || (play.level === level && play.stepsType === stepsType)) &&
      (source === undefined || sourcesOf(play).includes(source)),
  );
  const error = stats.error ?? list.error;
  return (
    <Page
      title="Scores"
      note={list.data && counted(plays.length, "play")}
      tools={
        <>
          <PlayerMenu />
          {(sources.length > 1 || source !== undefined) && (
            <QuietChoice
              icon={<DatabaseIcon />}
              all="All sources"
              options={sources.map((path) => ({ value: path, name: nameOf(path) }))}
              value={source}
              // The levels are those of all sources, so no one of them stays chosen.
              onChange={(next) => change({ source: next, level: undefined, doubles: undefined })}
            />
          )}
        </>
      }
      details={chart && <OpenChart path={chart} song={song} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {/* The charts scroll away with the list, because both need much room. */}
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto overscroll-contain rounded-lg">
        {stats.data && source === undefined && (
          <LevelChart
            levels={stats.data.levels}
            isChosen={(each) => each.level === level && each.stepsType === stepsType}
            onChoose={(next) =>
              change({ level: next?.level, doubles: next?.stepsType === StepsType.DANCE_DOUBLE || undefined })
            }
            plays={list.data && all}
          />
        )}
        {list.isPending && <Loading />}
        {list.data && all.length > 0 && plays.length === 0 && (
          <Notice
            title={level === undefined ? "No plays from there" : `No plays at level ${level}`}
            action={
              <Button
                variant="outline"
                onClick={() => change({ level: undefined, doubles: undefined, source: undefined })}
              >
                All plays
              </Button>
            }
          />
        )}
        {list.data && all.length === 0 && (
          <Notice title="No plays yet">
            A play shows here soon after the game has saved it. Plays on ArrowCloud show too, if you link your player
            there in{" "}
            <Link to="/settings/account" className="text-primary underline">
              Account
            </Link>
            .
          </Notice>
        )}
        {plays.length > 0 && (
          <div className="overflow-clip rounded-lg border bg-card text-card-foreground">
            <PlayTable plays={plays} count={count} open={chart} onOpen={open} />
            {plays.length > count && (
              <Button variant="ghost" className="my-1 w-full" onClick={() => setCount(count + ROWS)}>
                Show more
              </Button>
            )}
          </div>
        )}
      </div>
    </Page>
  );
}
