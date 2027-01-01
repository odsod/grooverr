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
  const before = new Map<string, Play[]>();
  // A level means something else in doubles.
  const highest = new Map<StepsType, number>();
  return plays
    .toReversed()
    .map((play) => {
      const ofChart = before.get(play.played.value ?? "") ?? [];
      let win = winOver(
        ofChart.filter((each) => canCompare(each, play)),
        play,
      );
      if (countsForLevel(play)) {
        const top = highest.get(play.stepsType);
        // The first pass of all says where a player begins, and is no win.
        if (play.passed && top !== undefined && play.level > top) win = { type: "new level", level: play.level };
        highest.set(play.stepsType, Math.max(top ?? 0, play.level));
      }
      before.set(play.played.value ?? "", [...ofChart, play]);
      return { play, win };
    })
    .toReversed();
}

const isKnown = (play: Play, field: "passed" | "scorePercent" | "musicRate") =>
  isFieldSet(play, PlaySchema.field[field]);

/** Another speed of the music is another task. An unknown one can be any, and a missed win is better than a false one. */
function canCompare(a: Play, b: Play): boolean {
  return a.musicRate === b.musicRate || !isKnown(a, "musicRate") || !isKnown(b, "musicRate");
}

/**
 * If the play shows that the player can do its level, or perhaps does. Slower music is easier, and the level of a missing chart
 * is not known. What is unknown counts, because without it a later pass would be called the first one.
 */
function countsForLevel(play: Play): boolean {
  const isSlow = isKnown(play, "musicRate") && play.musicRate < 1;
  const isFailed = isKnown(play, "passed") && !play.passed;
  return !isFailed && play.played.case === "chart" && !isSlow;
}

/** What a play did better than those of the same task before it. */
function winOver(before: Play[], play: Play): Win | undefined {
  if (!play.passed || before.length === 0) return undefined;
  const maybePassed = before.filter((each) => each.passed || !isKnown(each, "passed"));
  if (maybePassed.length === 0) return { type: "first pass" };
  // Else it is the first pass or a new best, and nobody knows which.
  if (!maybePassed.some(({ passed }) => passed)) return undefined;
  if (maybePassed.some((each) => !isKnown(each, "scorePercent"))) return undefined;
  const best = Math.max(...maybePassed.map(({ scorePercent }) => scorePercent));
  return play.scorePercent > best ? { type: "best", by: play.scorePercent - best } : undefined;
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

/** The first plays of all days, each day with the sum of all its plays. */
export function firstRows(plays: PlayWithWin[], count: number): (Day & { note: string })[] {
  let left = count;
  return byDay(plays).flatMap(({ day, plays: ofDay }) => {
    const shown = ofDay.slice(0, left);
    left -= shown.length;
    return shown.length === 0 ? [] : [{ day, plays: shown, note: sumUp(ofDay) }];
  });
}

/** Such as `16 of 17 passed · 1 new level · 2 new bests`. */
export function sumUp(plays: PlayWithWin[]): string {
  const passed = plays.filter(({ play }) => play.passed).length;
  // A site can have a play without saying it.
  const unknown = plays.filter(({ play }) => !isKnown(play, "passed")).length;
  const levels = plays.filter(({ win }) => win?.type === "new level").length;
  const firsts = plays.filter(({ win }) => win?.type === "first pass").length;
  const bests = plays.filter(({ win }) => win?.type === "best").length;
  return [
    `${passed} of ${plays.length - unknown} passed`,
    unknown > 0 && `${unknown} not known`,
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
    ({ play }) =>
      play.passed && isKnown(play, "scorePercent") && play.played.case === "chart" && play.stepsType === stepsType,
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
