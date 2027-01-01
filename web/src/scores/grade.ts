import { Play_Grade } from "@/gen/api/grooverr/v1/play_pb";

/** What the game shows for each grade of a passed play. */
const NAMES = new Map([
  [Play_Grade.QUINT, "★★★★★"],
  [Play_Grade.TIER01, "★★★★"],
  [Play_Grade.TIER02, "★★★"],
  [Play_Grade.TIER03, "★★"],
  [Play_Grade.TIER04, "★"],
  [Play_Grade.TIER05, "S+"],
  [Play_Grade.TIER06, "S"],
  [Play_Grade.TIER07, "S-"],
  [Play_Grade.TIER08, "A+"],
  [Play_Grade.TIER09, "A"],
  [Play_Grade.TIER10, "A-"],
  [Play_Grade.TIER11, "B+"],
  [Play_Grade.TIER12, "B"],
  [Play_Grade.TIER13, "B-"],
  [Play_Grade.TIER14, "C+"],
  [Play_Grade.TIER15, "C"],
  [Play_Grade.TIER16, "C-"],
  [Play_Grade.TIER17, "D"],
]);

/** Such as `A+`, or stars for the best ones. Empty for a play that failed. */
export function gradeText(grade: Play_Grade): string {
  return NAMES.get(grade) ?? "";
}
