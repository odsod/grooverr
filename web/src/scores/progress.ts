import { timestampDate } from "@bufbuild/protobuf/wkt";

import type { Score } from "@/gen/api/grooverr/v1/score_pb";
import type { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

/** What a play did better than all plays before it. */
export type Win = { type: "new level"; level: number } | { type: "first pass" } | { type: "best"; by: number };
export type Play = { score: Score; win: Win | undefined };
export type Day = { day: string; plays: Play[] };
type TrendPoint = { day: string; percent: number; isNewLevel: boolean };
export type LevelTrend = { level: number; points: TrendPoint[] };

/** Finds the wins. `scores` are all plays of a player, the last first, and the answer has the same order. */
export function findWins(scores: Score[]): Play[] {
  // The best score before, or nothing if it was never passed.
  const before = new Map<string, number | undefined>();
  // A level means something else in doubles.
  const highest = new Map<StepsType, number>();
  return scores
    .toReversed()
    .map((score) => {
      // Another speed of the music is another task.
      const key = `${score.played.value} ${score.musicRate}`;
      const best = before.get(key);
      let win = score.passed && before.has(key) ? winOver(best, score.scorePercent) : undefined;
      if (countsForLevel(score)) {
        const top = highest.get(score.stepsType);
        // The first pass of all says where a player begins, and is no win.
        if (top !== undefined && score.level > top) win = { type: "new level", level: score.level };
        highest.set(score.stepsType, Math.max(top ?? 0, score.level));
      }
      before.set(key, score.passed ? Math.max(best ?? 0, score.scorePercent) : best);
      return { score, win };
    })
    .toReversed();
}

/** If the play shows that the player can do its level. Slower music is easier, and the level of a missing chart is not known. */
function countsForLevel({ passed, played, musicRate }: Score): boolean {
  return passed && played.case === "chart" && musicRate >= 1;
}

function winOver(best: number | undefined, percent: number): Win | undefined {
  if (best === undefined) return { type: "first pass" };
  return percent > best ? { type: "best", by: percent - best } : undefined;
}

/** The plays of each day, where the person is, in the order that they have. A day is such as `2026-12-29`. */
export function byDay(plays: Play[]): Day[] {
  const days: Day[] = [];
  for (const play of plays) {
    const { playTime } = play.score;
    const day = playTime ? timestampDate(playTime).toLocaleDateString("sv") : "Unknown day";
    const last = days.at(-1);
    if (last?.day === day) last.plays.push(play);
    else days.push({ day, plays: [play] });
  }
  return days;
}

/** Such as `16 of 17 passed · 1 new level · 2 new bests`. */
export function sumUp(plays: Play[]): string {
  const passed = plays.filter(({ score }) => score.passed).length;
  const levels = plays.filter(({ win }) => win?.type === "new level").length;
  const firsts = plays.filter(({ win }) => win?.type === "first pass").length;
  const bests = plays.filter(({ win }) => win?.type === "best").length;
  return [
    `${passed} of ${plays.length} passed`,
    levels > 0 && `${levels} new ${levels === 1 ? "level" : "levels"}`,
    firsts > 0 && `${firsts} first ${firsts === 1 ? "pass" : "passes"}`,
    bests > 0 && `${bests} new ${bests === 1 ? "best" : "bests"}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The trend of each level that was passed, the lowest first. */
export function trendsOf(plays: Play[], stepsType: StepsType): LevelTrend[] {
  const passed = plays.filter(
    ({ score }) => score.passed && score.played.case === "chart" && score.stepsType === stepsType,
  );
  return [...Map.groupBy(passed, ({ score }) => score.level)]
    .map(([level, own]) => ({ level, points: trendOf(byDay(own)) }))
    .toSorted((a, b) => a.level - b.level);
}

/** The middle score of the plays of each day, the first day first. */
function trendOf(days: Day[]): TrendPoint[] {
  return days
    .flatMap(({ day, plays }) => {
      const percent = median(plays.map(({ score }) => score.scorePercent));
      return percent === undefined
        ? []
        : [{ day, percent, isNewLevel: plays.some(({ win }) => win?.type === "new level") }];
    })
    .toReversed();
}

function median(values: number[]): number | undefined {
  const sorted = values.toSorted((a, b) => a - b);
  const [low, high] = [sorted[Math.ceil(sorted.length / 2) - 1], sorted[Math.floor(sorted.length / 2)]];
  return low === undefined || high === undefined ? undefined : (low + high) / 2;
}
