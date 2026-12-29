import { timestampDate } from "@bufbuild/protobuf/wkt";

import type { Score } from "@/gen/api/grooverr/v1/score_pb";

/** The plays of each day, where the person is, in the order that they have. A day is such as `2026-12-29`. */
export function byDay(scores: Score[]): { day: string; scores: Score[] }[] {
  const days: { day: string; scores: Score[] }[] = [];
  for (const score of scores) {
    const day = score.playTime ? timestampDate(score.playTime).toLocaleDateString("sv") : "Unknown day";
    const last = days.at(-1);
    if (last?.day === day) last.scores.push(score);
    else days.push({ day, scores: [score] });
  }
  return days;
}
