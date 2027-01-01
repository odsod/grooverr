import { type Steps, Steps_Note_Type, type Steps_Note } from "@/gen/api/grooverr/v1/steps_pb";

/** Names one of the steps of a song. A chart that the library does not have has no path, and then its place does it. */
export function keyOf({ chart }: Pick<Steps, "chart">, index: number): string {
  return chart || String(index);
}

/** A player must do something at this note. */
export function isStep({ type, fake }: Steps_Note): boolean {
  return type !== Steps_Note_Type.MINE && !fake;
}

/** The place of the first note that starts at this time or later. The notes are in order of time. */
export function firstFrom(notes: Steps_Note[], seconds: number): number {
  let [low, high] = [0, notes.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((notes[middle]?.startOffsetSeconds ?? 0) < seconds) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** The beat at a time, with its fraction. Before the first and after the last, the tempo goes on. */
export function beatAt(beats: number[], seconds: number): number {
  const place = Math.max(
    Math.min(
      beats.findLastIndex((beat) => beat <= seconds),
      beats.length - 2,
    ),
    0,
  );
  const from = beats[place] ?? 0;
  const length = (beats[place + 1] ?? from) - from;
  return length > 0 ? place + (seconds - from) / length : place;
}

/** When the last arrow ends. */
export function endOf(notes: Steps_Note[]): number {
  return notes.reduce((end, note) => Math.max(end, note.startOffsetSeconds, note.endOffsetSeconds), 0);
}

/** How many steps there are in each part of the song, from 0 to 1 for the part with the most. */
export function density(notes: Steps_Note[], seconds: number, parts: number): number[] {
  const counts = Array.from({ length: parts }, () => 0);
  for (const note of notes) {
    if (!isStep(note)) continue;
    const part = Math.floor((note.startOffsetSeconds / seconds) * parts);
    if (part in counts) counts[part] = (counts[part] ?? 0) + 1;
  }
  const most = Math.max(1, ...counts);
  return counts.map((count) => count / most);
}

const LEFT = 90;
const DOWN = 0;
const UP = 180;
const RIGHT = -90;
const PAD = [LEFT, DOWN, UP, RIGHT];
const PUMP_PAD = [45, 135, undefined, -135, -45];

/** For each column, how far its arrow turns from down, in degrees. `undefined` is a column without a direction. */
export function directions({ columnCount }: Pick<Steps, "columnCount">): (number | undefined)[] {
  const pad = columnCount % PAD.length === 0 ? PAD : columnCount % PUMP_PAD.length === 0 ? PUMP_PAD : [undefined];
  return Array.from({ length: columnCount }, (_, column) => pad[column % pad.length]);
}
