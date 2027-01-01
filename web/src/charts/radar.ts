import { isFieldSet } from "@bufbuild/protobuf";

import { counted } from "@/components/counted";
import { type Chart, type Chart_Stats, Chart_StatsSchema } from "@/gen/api/grooverr/v1/chart_pb";

/** One axis of the Grooverr Radar, for one chart. */
export type Axis = {
  name: string;
  /** What the axis is about. */
  explanation: string;
  /** The value, such as `12%`. */
  text: string;
  /** The counts behind the value, such as `8 footswitches, 2 jacks in 512 steps`. */
  counts: string;
  /** How far it is to the edge, from 0 to 1. Not set if nobody knows. */
  share: number | undefined;
};

/** The names of the counts that a part of the steps or measures can have. */
type Count =
  | "stepCount"
  | "measureCount"
  | "timedStreamMeasureCount"
  | "holdCount"
  | "rollCount"
  | "jumpCount"
  | "crossoverCount"
  | "footswitchCount"
  | "sideswitchCount"
  | "jackCount"
  | "bracketCount";

type Part = { count: Count; name: string; plural?: string };

/** An axis that says how often something is there. */
type PartAxis = { name: string; explanation: string; edge: number; parts: Part[]; whole: Part };

const STEPS: Part = { count: "stepCount", name: "step" };

/** The notes in one second at the edge of Speed. */
const SPEED_EDGE = 16;

/** The edges are the same for all charts, so that two shapes can be compared. The PRD of the library has them too. */
const PART_AXES: PartAxis[] = [
  {
    name: "Stream",
    explanation:
      "How much of the chart is stream: measures with 16 steps or more, or with 8 in a fast song, from 240 BPM.",
    edge: 0.8,
    parts: [{ count: "timedStreamMeasureCount", name: "measure of stream", plural: "measures of stream" }],
    whole: { count: "measureCount", name: "measure" },
  },
  {
    name: "Holds",
    explanation: "How often an arrow must be held down, or tapped many times.",
    edge: 0.25,
    parts: [
      { count: "holdCount", name: "hold" },
      { count: "rollCount", name: "roll" },
    ],
    whole: STEPS,
  },
  {
    name: "Jumps",
    explanation: "How many of the steps are two or more arrows at once.",
    edge: 0.2,
    parts: [{ count: "jumpCount", name: "jump" }],
    whole: STEPS,
  },
  {
    name: "Twist",
    explanation: "How often the legs cross, so that the body turns.",
    edge: 0.1,
    parts: [{ count: "crossoverCount", name: "crossover" }],
    whole: STEPS,
  },
  {
    name: "Tricks",
    explanation:
      "How often the feet do something special: change on one arrow, repeat an arrow fast, or press two arrows with one foot.",
    edge: 0.15,
    parts: [
      { count: "footswitchCount", name: "footswitch", plural: "footswitches" },
      { count: "sideswitchCount", name: "sideswitch", plural: "sideswitches" },
      { count: "jackCount", name: "jack" },
      { count: "bracketCount", name: "bracket" },
    ],
    whole: STEPS,
  },
];

/** The axes of a chart, clockwise from the top. Not set if it has no counted steps. */
export function radarOf({ stats }: Chart): Axis[] | undefined {
  if (!stats || stats.stepCount === 0) return undefined;
  return [speedOf(stats), ...PART_AXES.map((axis) => partOf(axis, stats))];
}

function speedOf(stats: Chart_Stats): Axis {
  const name = "Speed";
  const explanation = "The most notes in one second, at the fastest place of the chart.";
  if (!isFieldSet(stats, Chart_StatsSchema.field.peakNotesPerSecond)) return unknown(name, explanation);
  const notes = stats.peakNotesPerSecond.toFixed(1);
  const share = Math.min(1, stats.peakNotesPerSecond / SPEED_EDGE);
  return { name, explanation, text: `${notes}/s`, counts: `${notes} notes in one second`, share };
}

function partOf({ name, explanation, edge, parts, whole }: PartAxis, stats: Chart_Stats): Axis {
  const isKnown = [...parts, whole].every(({ count }) => isFieldSet(stats, Chart_StatsSchema.field[count]));
  const all = stats[whole.count];
  if (!isKnown || all === 0) return unknown(name, explanation);
  const value = parts.reduce((sum, { count }) => sum + stats[count], 0) / all;
  const found = parts.filter(({ count }) => stats[count] > 0);
  const names = found.map((part) => counted(stats[part.count], part.name, part.plural)).join(", ");
  const counts = `${names || "None"} in ${counted(all, whole.name)}`;
  return { name, explanation, text: percent(value), counts, share: Math.min(1, value / edge) };
}

function unknown(name: string, explanation: string): Axis {
  return { name, explanation, text: "not known", counts: "Not known for this chart", share: undefined };
}

/** A little is not the same as nothing. */
function percent(value: number): string {
  return value > 0 && value < 0.005 ? "<1%" : `${Math.round(value * 100)}%`;
}

/** The distance from the center to the edge. */
export const RADIUS = 100;
/** Zero is not in the center, so that the shape stays whole. */
const ZERO = 0.1;

/** The place of a share on an axis, with the center at 0, 0. The first axis goes up, and the others follow clockwise. */
export function pointOf(index: number, share: number): { x: number; y: number } {
  const angle = (index / (PART_AXES.length + 1)) * 2 * Math.PI;
  const distance = RADIUS * (ZERO + (1 - ZERO) * share);
  return { x: distance * Math.sin(angle), y: -distance * Math.cos(angle) };
}
