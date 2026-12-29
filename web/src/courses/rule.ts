import type { Course_Entry } from "@/gen/api/grooverr/v1/course_pb";

/** What a person reads for a rule that picks a song. */
export type Surprise = {
  /** Such as `120-140 BPM`. Empty if any song of the levels fits. */
  parts: string[];
  min?: number | undefined;
  max?: number | undefined;
};

const ORDERS = new Map([
  ["MostPlays", "most played"],
  ["FewestPlays", "least played"],
  ["TopGrades", "best grade"],
  ["LowestGrades", "worst grade"],
  ["BEST", "most played"],
  ["WORST", "least played"],
  ["GRADEBEST", "best grade"],
  ["GRADEWORST", "worst grade"],
]);

/** The first place needs no number. */
const place = (order: string, number: string) =>
  number === "1" ? `the ${ORDERS.get(order) ?? order}` : `the ${ORDERS.get(order) ?? order}, number ${number}`;

/** Reads the rule of an entry, see `rule` in `course.proto`. A part that we do not know is shown as it is. */
export function readRule(rule: string, { minLevel, maxLevel }: Pick<Course_Entry, "minLevel" | "maxLevel">): Surprise {
  const levels = maxLevel > 0 ? { min: minLevel, max: maxLevel } : {};
  if (rule === "*") return { parts: [], ...levels };
  if (rule.endsWith("/*")) return { parts: [`from ${rule.slice(0, -2)}`], ...levels };
  const short = /^((?:GRADE)?(?:BEST|WORST))(\d+)$/.exec(rule);
  if (short) return { parts: [place(short[1] ?? "", short[2] ?? "")], ...levels };

  const surprise: Surprise = { parts: [], ...levels };
  for (const part of rule.split(/(?<!\\):/)) {
    const [name = "", ...rest] = part.split("=");
    const value = rest.join("=").replaceAll(/\\(.)/g, "$1");
    if (name === "METER") {
      const [min, max] = value.split("-").map(Number);
      surprise.min = min;
      surprise.max = max ?? min;
    } else if (name === "BPMRANGE") surprise.parts.push(`${value} BPM`);
    else if (name === "DURATION") surprise.parts.push(value.split("-").map(clock).join(" to "));
    else if (name === "GROUP") surprise.parts.push(`from ${value}`);
    else if (name === "ARTIST") surprise.parts.push(`by ${value}`);
    else if (name === "SORT") surprise.parts.push(place(...sortOf(value)));
    else surprise.parts.push(part);
  }
  return surprise;
}

function sortOf(value: string): [string, string] {
  const [order = "", number = ""] = value.split(",");
  return [order, number];
}

const clock = (seconds: string) =>
  `${Math.floor(Number(seconds) / 60)}:${String(Number(seconds) % 60).padStart(2, "0")}`;
