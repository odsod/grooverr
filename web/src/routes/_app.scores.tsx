import { useInfiniteQuery, useQuery } from "@connectrpc/connect-query";
import { keepPreviousData } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ListSection } from "@/components/list-section";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { PlayerService } from "@/gen/api/grooverr/v1/player_service_pb";
import { ScoreService } from "@/gen/api/grooverr/v1/score_service_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { byDay } from "@/scores/days";
import { LevelChart } from "@/scores/level-chart";
import { ScoreRow } from "@/scores/score-row";
import { type OpenSearch, readOpenSearch } from "@/songs/open-search";

const PAGE_SIZE = 200;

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
      <Notice title="You have no player">Choose one above to see its scores.</Notice>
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
  const list = useInfiniteQuery(
    ScoreService.method.listScores,
    {
      parent: player,
      filter: level === undefined ? "" : `level == ${level} && steps_type == "${StepsType[stepsType]}"`,
      maxPageSize: PAGE_SIZE,
      pageToken: "",
    },
    {
      pageParamKey: "pageToken",
      getNextPageParam: (page) => page.nextPageToken || undefined,
      // The list stays until that of another level is there.
      placeholderData: keepPreviousData,
    },
  );
  const scores = list.data?.pages.flatMap((page) => page.results) ?? [];
  const total = list.data?.pages.at(-1)?.totalSize;
  const error = stats.error ?? list.error;
  return (
    <Page
      title="Scores"
      note={total !== undefined && counted(total, "play")}
      tools={<PlayerMenu />}
      details={chart && <OpenChart path={chart} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {stats.data && (
        <LevelChart
          levels={stats.data.levels}
          isChosen={(each) => each.level === level && each.stepsType === stepsType}
          onChoose={(next) =>
            change({ level: next?.level, doubles: next?.stepsType === StepsType.DANCE_DOUBLE || undefined })
          }
        />
      )}
      {list.isPending && <Loading />}
      {total === 0 && <Notice title="No plays yet">A play shows here soon after the game has saved it.</Notice>}
      {scores.length > 0 && (
        <ListBox>
          {byDay(scores).map(({ day, scores: plays }) => (
            <ListSection key={day} name={day}>
              {plays.map((score) => (
                <ScoreRow key={score.path} score={score} open={chart} onOpen={open} />
              ))}
            </ListSection>
          ))}
          {list.hasNextPage && (
            <Button
              variant="ghost"
              className="my-1 w-full"
              disabled={list.isFetching}
              onClick={() => void list.fetchNextPage()}
            >
              Show more
            </Button>
          )}
        </ListBox>
      )}
    </Page>
  );
}
