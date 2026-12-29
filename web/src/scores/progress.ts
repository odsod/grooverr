import { timestampDate } from "@bufbuild/protobuf/wkt";

import type { Score } from "@/gen/api/grooverr/v1/score_pb";

/** What a play did better than all plays before it. */
export type Win = { type: "first pass" } | { type: "best"; by: number };
export type Play = { score: Score; win: Win | undefined };
export type Day = { day: string; plays: Play[] };

/** Finds the wins. `scores` are all plays of a player, the last first, and the answer has the same order. */
export function findWins(scores: Score[]): Play[] {
  // The best score before, or nothing if it was never passed.
  const before = new Map<string, number | undefined>();
  return scores
    .toReversed()
    .map((score) => {
      // Another speed of the music is another task.
      const key = `${score.played.value} ${score.musicRate}`;
      const best = before.get(key);
      const win = score.passed && before.has(key) ? winOver(best, score.scorePercent) : undefined;
      before.set(key, score.passed ? Math.max(best ?? 0, score.scorePercent) : best);
      return { score, win };
    })
    .toReversed();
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

/** Such as `16 of 17 passed · 2 new bests`. */
export function sumUp(plays: Play[]): string {
  const passed = plays.filter(({ score }) => score.passed).length;
  const firsts = plays.filter(({ win }) => win?.type === "first pass").length;
  const bests = plays.filter(({ win }) => win?.type === "best").length;
  return [
    `${passed} of ${plays.length} passed`,
    firsts > 0 && `${firsts} first ${firsts === 1 ? "pass" : "passes"}`,
    bests > 0 && `${bests} new ${bests === 1 ? "best" : "bests"}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The middle score of the passed plays of each day, the first day first. A day without a pass has none. */
export function trendOf(days: Day[]): { day: string; percent: number }[] {
  return days
    .flatMap(({ day, plays }) => {
      const percent = median(plays.filter(({ score }) => score.passed).map(({ score }) => score.scorePercent));
      return percent === undefined ? [] : [{ day, percent }];
    })
    .toReversed();
}

function median(values: number[]): number | undefined {
  const sorted = values.toSorted((a, b) => a - b);
  const [low, high] = [sorted[Math.ceil(sorted.length / 2) - 1], sorted[Math.floor(sorted.length / 2)]];
  return low === undefined || high === undefined ? undefined : (low + high) / 2;
}
