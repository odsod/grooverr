import { Score_Grade } from "@/gen/api/grooverr/v1/score_pb";

/** What the game shows for each grade of a passed play. */
const NAMES = new Map([
  [Score_Grade.QUINT, "★★★★★"],
  [Score_Grade.TIER01, "★★★★"],
  [Score_Grade.TIER02, "★★★"],
  [Score_Grade.TIER03, "★★"],
  [Score_Grade.TIER04, "★"],
  [Score_Grade.TIER05, "S+"],
  [Score_Grade.TIER06, "S"],
  [Score_Grade.TIER07, "S-"],
  [Score_Grade.TIER08, "A+"],
  [Score_Grade.TIER09, "A"],
  [Score_Grade.TIER10, "A-"],
  [Score_Grade.TIER11, "B+"],
  [Score_Grade.TIER12, "B"],
  [Score_Grade.TIER13, "B-"],
  [Score_Grade.TIER14, "C+"],
  [Score_Grade.TIER15, "C"],
  [Score_Grade.TIER16, "C-"],
  [Score_Grade.TIER17, "D"],
]);

/** Such as `A+`, or stars for the best ones. Empty for a play that failed. */
export function gradeText(grade: Score_Grade): string {
  return NAMES.get(grade) ?? "";
}
