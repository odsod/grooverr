import { type Steps, type Steps_Note, Steps_Note_Type } from "@/gen/api/grooverr/v1/steps_pb";
import sheetUrl from "@/preview/cel/cel.webp";
import { beatAt, directions, firstFrom, isStep } from "@/preview/notes";

/** All images of the noteskin, from `tools/cel.py`, which has the same numbers. Its arrows point down. */
const SHEET = new Image();
SHEET.src = sheetUrl;
/** The size of an arrow in the sheet, and how many are side by side. */
const CELL = 160;
const WIDTH = 16;
/** The pictures of an arrow while its color flows through it once, which takes two beats. */
const FRAMES = 32;
/** The same for the light in a mine, four times in each beat. */
const MINE_FRAMES = 8;
/** The place of each image: first the arrows, color by color, and then a new row for each group. */
const MINE = 12 * WIDTH;
const SQUARE = 13 * WIDTH;
const ARROW_TARGET = {
  bright: 14 * WIDTH,
  frames: 4,
  dark: 14 * WIDTH + 4,
  flash: 14 * WIDTH + 5,
  held: 14 * WIDTH + 6,
};
const LIFT = 14 * WIDTH + 7;
/** For a pad whose arrows we do not know. */
const SQUARE_TARGET = {
  bright: 14 * WIDTH + 8,
  frames: 1,
  dark: 14 * WIDTH + 9,
  flash: 14 * WIDTH + 10,
  held: 14 * WIDTH + 10,
};
/** The holds and rolls, each before and while a player is on it, below all others and an empty row. */
const LONG = { top: 16 * CELL, width: 64, body: 256, cap: 32 };
/** The part of a lane that an arrow fills, and how much larger the image of a flash is. */
const FILLED = 64 / 70;
const FLASH_SIZE = 106 / 70;
/** The color of each rhythm. The others have that of the triplets, as in the game. */
const COLORS = new Map([
  [4, 0],
  [8, 1],
  [16, 3],
  [32, 4],
  [64, 5],
]);
const TRIPLETS = 2;
/** How long the flash after a step is, in seconds. */
const FLASH = 0.15;
/** A person can ask for it in the settings of their device. Then only the arrows go up. */
const CALM = window.matchMedia("(prefers-reduced-motion: reduce)");

type Scene = {
  steps: Steps;
  /** Where the music is, in seconds. */
  now: number;
  /** The speed of the arrows, as the game writes it: `C500` is one arrow of space for each beat at 500 BPM. */
  speed: number;
};

/** The size of the lanes in the page, and how many real pixels one of its pixels has. */
type Size = { width: number; height: number; scale: number };

/** Draws the arrows as they are now, with the targets at the top. One painter is for one chart on one canvas. */
export function lanePainter(canvas: HTMLCanvasElement, steps: Steps) {
  const context = canvas.getContext("2d");
  const longest = steps.notes.reduce(
    (most, note) => Math.max(most, note.endOffsetSeconds - note.startOffsetSeconds),
    0,
  );
  let size: Size = { width: 0, height: 0, scale: 0 };
  let sprites = new Sprites(steps, 0);

  return ({ now, speed }: Omit<Scene, "steps">) => {
    if (!context || !SHEET.complete) return;
    const next = { width: canvas.clientWidth, height: canvas.clientHeight, scale: window.devicePixelRatio };
    if (next.width !== size.width || next.height !== size.height || next.scale !== size.scale) {
      size = next;
      canvas.width = Math.round(size.width * size.scale);
      canvas.height = Math.round(size.height * size.scale);
      context.imageSmoothingQuality = "high";
      sprites = new Sprites(steps, Math.min(size.width / steps.columnCount, 72) * size.scale);
    }
    context.clearRect(0, 0, canvas.width, canvas.height);
    paint(context, sprites, longest, { steps, now, speed });
  };
}

function paint(context: CanvasRenderingContext2D, sprites: Sprites, longest: number, { steps, now, speed }: Scene) {
  const { width, height } = context.canvas;
  const { size } = sprites;
  if (size === 0) return;
  const left = (width - size * steps.columnCount) / 2;
  const target = size * 0.75;
  const perSecond = (speed / 60) * size;
  const x = (column: number) => left + size * (column + 0.5);
  const y = (seconds: number) => target + (seconds - now) * perSecond;

  // A note is over when it has left at the top, and a long one can have started long before.
  const past = longest + Math.max(FLASH, (target + size) / perSecond);
  const from = firstFrom(steps.notes, now - past);
  const to = firstFrom(steps.notes, now + (height + size - target) / perSecond);
  const notes = steps.notes.slice(from, to);
  const beat = CALM.matches ? undefined : beatAt(steps.beatOffsetsSeconds, now);

  for (let column = 0; column < steps.columnCount; column += 1) {
    const { bright, frames, dark } = sprites.hasArrow(column) ? ARROW_TARGET : SQUARE_TARGET;
    const place = { x: x(column), y: target, turn: sprites.turn(column) };
    sprites.draw(context, dark, place);
    sprites.draw(context, bright + wrapped(Math.floor(beat ?? 0), frames), { ...place, alpha: lightOf(beat) });
  }

  // The last first, so that the next step is on top.
  for (const note of notes.toReversed()) {
    const { type, column, startOffsetSeconds: start, endOffsetSeconds: end } = note;
    const isLong = type === Steps_Note_Type.HOLD || type === Steps_Note_Type.ROLL;
    // What was stepped on is gone, but a mine goes past.
    const goesPast = !isStep(note);
    if (!goesPast && (isLong ? end : start) < now) continue;
    const top = goesPast ? y(start) : Math.max(y(start), target);
    const alpha = note.fake ? 0.35 : 1;
    if (isLong) {
      const kind = (type === Steps_Note_Type.HOLD ? 0 : 2) + (start <= now ? 1 : 0);
      context.globalAlpha = alpha;
      sprites.drawLong(context, kind, x(column), top, Math.max(y(end), top));
    }
    const hasArrow = sprites.hasArrow(column);
    // A mine goes round once in each beat.
    const turn = type === Steps_Note_Type.MINE ? -360 * (beat ?? 0) : sprites.turn(column);
    sprites.draw(context, imageOf(note, hasArrow, beat ?? 0), { x: x(column), y: top, turn, alpha });
  }

  for (const note of notes) {
    const { column, startOffsetSeconds: start, endOffsetSeconds: end } = note;
    if (!isStep(note) || start > now) continue;
    const { flash, held } = sprites.hasArrow(column) ? ARROW_TARGET : SQUARE_TARGET;
    const place = { x: x(column), y: target, turn: sprites.turn(column), size: FLASH_SIZE };
    if (now < end) sprites.draw(context, held, place);
    const gone = (now - start) / FLASH;
    if (gone < 1) sprites.draw(context, flash, { ...place, alpha: 1 - gone ** 2 });
  }
}

/** How bright the targets are: full at the start of each beat, and then a little darker. Not set if nothing may pulse. */
function lightOf(beat: number | undefined): number {
  if (beat === undefined) return 0.55;
  return 1 - 0.45 * Math.min(Math.max(wrapped(beat, 1) * 4 - 1, 0), 1);
}

function imageOf({ type, quantization }: Steps_Note, hasArrow: boolean, beat: number): number {
  if (type === Steps_Note_Type.MINE) return MINE + Math.floor(wrapped(beat * 4, 1) * MINE_FRAMES);
  const color = COLORS.get(quantization) ?? TRIPLETS;
  if (!hasArrow) return SQUARE + color;
  return type === Steps_Note_Type.LIFT ? LIFT : color * FRAMES + Math.floor(wrapped(beat / 2, 1) * FRAMES);
}

/** From 0 to the length, also for what is before 0. */
function wrapped(value: number, length: number): number {
  return ((value % length) + length) % length;
}

type Place = {
  /** The middle, in real pixels. */
  x: number;
  y: number;
  /** In degrees. */
  turn: number;
  /** In lanes. */
  size?: number;
  alpha?: number;
};

/** Draws the images of the sheet at the size of the lanes. */
class Sprites {
  /** Of one lane, in real pixels. */
  readonly size: number;
  readonly #turns: (number | undefined)[];
  readonly #longs = new Map<number, OffscreenCanvas>();

  constructor(steps: Steps, size: number) {
    this.size = size;
    this.#turns = directions(steps);
  }

  /** If we know where the arrow of a column points. Else it is a square. */
  hasArrow(column: number): boolean {
    return this.#turns[column] !== undefined;
  }

  turn(column: number): number {
    return this.#turns[column] ?? 0;
  }

  draw(context: CanvasRenderingContext2D, image: number, { x, y, turn, size = 1, alpha = 1 }: Place) {
    const edge = this.size * size;
    const angle = (turn * Math.PI) / 180;
    const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
    context.globalAlpha = alpha;
    context.setTransform(cos, sin, -sin, cos, x, y);
    const [left, top] = [(image % WIDTH) * CELL, Math.floor(image / WIDTH) * CELL];
    context.drawImage(SHEET, left, top, CELL, CELL, -edge / 2, -edge / 2, edge, edge);
    context.resetTransform();
  }

  /** A hold or a roll, from its arrow to its end. Its cap comes after the end. */
  drawLong(context: CanvasRenderingContext2D, kind: number, x: number, top: number, end: number) {
    const width = Math.round(this.size * FILLED);
    const body = Math.round((width * LONG.body) / LONG.width);
    const cap = Math.round((width * LONG.cap) / LONG.width);
    const sprite = kept(this.#longs, kind, () =>
      spriteOf(width, body + cap, (on) => {
        const left = kind * CELL;
        on.drawImage(SHEET, left, LONG.top, LONG.width, LONG.body, 0, 0, width, body);
        on.drawImage(SHEET, left, LONG.top + LONG.body, LONG.width, LONG.cap, 0, body, width, cap);
      }),
    );
    // Whole pixels, or the joints of a long body show.
    const left = Math.round(x - width / 2);
    const bottom = Math.round(end);
    context.drawImage(sprite, 0, body, width, cap, left, bottom, width, cap);
    for (let low = bottom; low > top; low -= body) {
      const height = Math.min(body, Math.ceil(low - top));
      context.drawImage(sprite, 0, body - height, width, height, left, low - height, width, height);
    }
  }
}

function spriteOf(
  width: number,
  height: number,
  draw: (on: OffscreenCanvasRenderingContext2D) => void,
): OffscreenCanvas {
  const sprite = new OffscreenCanvas(width, height);
  const context = sprite.getContext("2d");
  if (context) {
    context.imageSmoothingQuality = "high";
    draw(context);
  }
  return sprite;
}

/** What the map has for the key. If it has nothing, `make` makes it. */
function kept<Key, Value>(map: Map<Key, Value>, key: Key, make: () => Value): Value {
  const found = map.get(key);
  if (found !== undefined) return found;
  const made = make();
  map.set(key, made);
  return made;
}
