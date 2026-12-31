import { useQuery } from "@connectrpc/connect-query";
import { createFileRoute } from "@tanstack/react-router";
import { useMemo, useState } from "react";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ListSection } from "@/components/list-section";
import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { NoPlayer } from "@/players/no-player";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { LevelChart } from "@/scores/level-chart";
import { byDay, findWins, sumUp } from "@/scores/progress";
import { ScoreColumns, ScoreRow } from "@/scores/score-row";
import { useAllScores } from "@/scores/use-all-scores";
import { type OpenSearch, readOpenSearch } from "@/songs/open-search";

/** How many rows show at first. */
const ROWS = 200;

/** `level` is the one whose plays show, in singles or `doubles`. Not set for all plays. */
type ScoresSearch = OpenSearch & { level?: number | undefined; doubles?: true | undefined };

export const Route = createFileRoute("/_app/scores")({
  validateSearch: (search: Record<string, unknown>): ScoresSearch => ({
    ...readOpenSearch(search),
    ...(typeof search.level === "number" && { level: search.level }),
    ...(search.doubles === true && { doubles: true }),
  }),
  component: ScoresPage,
});

function ScoresPage() {
  const player = useChosenPlayer();
  if (player !== "") return <Scores key={player} player={player} />;
  return (
    <Page title="Scores" tools={<PlayerMenu />}>
      <Notice title="Whose scores?">
        <NoPlayer /> To see the scores of another player, choose one above.
      </Notice>
    </Page>
  );
}

/** The plays of a player, the last first, and how many were passed at each level. */
function Scores({ player }: { player: string }) {
  const { chart, level, doubles } = Route.useSearch();
  const navigate = Route.useNavigate();
  const change = (next: ScoresSearch) => void navigate({ search: (old) => ({ ...old, ...next }), replace: true });
  const open = (next: string | undefined) => change({ chart: next });

  const stats = useQuery(PlayerService.method.getPlayerStats, { path: `${player}/stats` });
  const stepsType = doubles ? StepsType.DANCE_DOUBLE : StepsType.DANCE_SINGLE;
  const list = useAllScores(player);
  const [count, setCount] = useState(ROWS);
  // The wins need all plays, also those of another level.
  const all = useMemo(() => findWins(list.data ?? []), [list.data]);
  const plays =
    level === undefined ? all : all.filter(({ score }) => score.level === level && score.stepsType === stepsType);
  const error = stats.error ?? list.error;
  return (
    <Page
      title="Scores"
      note={list.data && counted(plays.length, "play")}
      tools={<PlayerMenu />}
      details={chart && <OpenChart path={chart} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {/* The charts scroll away with the list, because both need much room. */}
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto overscroll-contain rounded-lg">
        {stats.data && (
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
        {list.data && plays.length === 0 && (
          <Notice title="No plays yet">A play shows here soon after the game has saved it.</Notice>
        )}
        {plays.length > 0 && (
          <div className="@container overflow-clip rounded-lg border bg-card text-card-foreground">
            <ScoreColumns />
            {byDay(plays.slice(0, count)).map(({ day, plays: ofDay }) => (
              <ListSection key={day} name={day} note={sumUp(ofDay)}>
                {ofDay.map((play) => (
                  <ScoreRow key={play.score.path} {...play} open={chart} onOpen={open} />
                ))}
              </ListSection>
            ))}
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
