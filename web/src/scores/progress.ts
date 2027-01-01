import { isFieldSet } from "@bufbuild/protobuf";
import { type Timestamp, timestampDate } from "@bufbuild/protobuf/wkt";

import { type Play, PlaySchema } from "@/gen/api/grooverr/v1/play_pb";
import type { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

/** What a play did better than all plays before it. */
export type Win = { type: "new level"; level: number } | { type: "first pass" } | { type: "best"; by: number };
export type PlayWithWin = { play: Play; win: Win | undefined };
export type Day = { day: string; plays: PlayWithWin[] };
type TrendPoint = { day: string; percent: number; isNewLevel: boolean };
export type LevelTrend = { level: number; points: TrendPoint[] };

/** When it was danced, or if only a site has it, when the site received it. */
function timeOf({ playTime, receiveTime }: Play): Timestamp | undefined {
  return playTime ?? receiveTime;
}

/** Finds the wins. `plays` are all plays of a player, the last first, and the answer has the same order. */
export function findWins(plays: Play[]): PlayWithWin[] {
  // The best score before, or nothing if it was never passed.
  const before = new Map<string, number | undefined>();
  // A level means something else in doubles.
  const highest = new Map<StepsType, number>();
  return plays
    .toReversed()
    .map((play) => {
      // Another speed of the music is another task.
      const key = `${play.played.value} ${play.musicRate}`;
      const best = before.get(key);
      let win = play.passed && before.has(key) ? winOver(best, play.scorePercent) : undefined;
      if (countsForLevel(play)) {
        const top = highest.get(play.stepsType);
        // The first pass of all says where a player begins, and is no win.
        if (top !== undefined && play.level > top) win = { type: "new level", level: play.level };
        highest.set(play.stepsType, Math.max(top ?? 0, play.level));
      }
      before.set(key, play.passed ? Math.max(best ?? 0, play.scorePercent) : best);
      return { play, win };
    })
    .toReversed();
}

/**
 * If the play shows that the player can do its level. Slower music is easier, and the level of a missing chart is not known. An
 * unknown speed counts, because without it a later pass would be called the first one.
 */
function countsForLevel(play: Play): boolean {
  const isSlow = isFieldSet(play, PlaySchema.field.musicRate) && play.musicRate < 1;
  return play.passed && play.played.case === "chart" && !isSlow;
}

function winOver(best: number | undefined, percent: number): Win | undefined {
  if (best === undefined) return { type: "first pass" };
  return percent > best ? { type: "best", by: percent - best } : undefined;
}

/** The plays of each day, where the person is, in the order that they have. A day is such as `2026-12-29`. */
export function byDay(plays: PlayWithWin[]): Day[] {
  const days: Day[] = [];
  for (const each of plays) {
    const time = timeOf(each.play);
    const day = time ? timestampDate(time).toLocaleDateString("sv") : "Unknown day";
    const last = days.at(-1);
    if (last?.day === day) last.plays.push(each);
    else days.push({ day, plays: [each] });
  }
  return days;
}

/** Such as `16 of 17 passed · 1 new level · 2 new bests`. */
export function sumUp(plays: PlayWithWin[]): string {
  const passed = plays.filter(({ play }) => play.passed).length;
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
export function trendsOf(plays: PlayWithWin[], stepsType: StepsType): LevelTrend[] {
  const passed = plays.filter(
    ({ play }) => play.passed && play.played.case === "chart" && play.stepsType === stepsType,
  );
  return [...Map.groupBy(passed, ({ play }) => play.level)]
    .map(([level, own]) => ({ level, points: trendOf(byDay(own)) }))
    .toSorted((a, b) => a.level - b.level);
}

/** The middle score of the plays of each day, the first day first. */
function trendOf(days: Day[]): TrendPoint[] {
  return days
    .flatMap(({ day, plays }) => {
      const percent = median(plays.map(({ play }) => play.scorePercent));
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
