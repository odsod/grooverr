import { type Steps, type Steps_Note, Steps_Note_Type } from "@/gen/api/grooverr/v1/steps_pb";
import { directions, firstFrom, isStep } from "@/preview/notes";

/** An arrow that points down, in a square from -1 to 1. */
const ARROW = new Path2D("M0 .86 .86 0 .56 -.3 .22 .04V-.86H-.22V.04L-.56 -.3-.86 0Z");
const NO_DIRECTION = new Path2D("M-.7 -.7H.7V.7H-.7Z");
/** How long a target is lit after a step, in seconds. */
const LIT = 0.12;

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
  let sprites = new Sprites(canvas, steps, 0);

  return ({ now, speed }: Omit<Scene, "steps">) => {
    if (!context) return;
    const next = { width: canvas.clientWidth, height: canvas.clientHeight, scale: window.devicePixelRatio };
    if (next.width !== size.width || next.height !== size.height || next.scale !== size.scale) {
      size = next;
      canvas.width = Math.round(size.width * size.scale);
      canvas.height = Math.round(size.height * size.scale);
      sprites = new Sprites(canvas, steps, Math.min(size.width / steps.columnCount, 72) * size.scale);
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
  const past = longest + Math.max(LIT, (target + size) / perSecond);
  const from = firstFrom(steps.notes, now - past);
  const to = firstFrom(steps.notes, now + (height + size - target) / perSecond);
  const notes = steps.notes.slice(from, to);

  const lit = new Set(
    notes
      .filter((note) => isStep(note) && note.startOffsetSeconds <= now)
      .filter((note) => now < Math.max(note.startOffsetSeconds + LIT, note.endOffsetSeconds))
      .map((note) => note.column),
  );
  for (let column = 0; column < steps.columnCount; column += 1) {
    sprites.draw(context, column, lit.has(column) ? "lit" : "target", x(column), target);
  }

  // The last first, so that the next step is on top.
  for (const note of notes.toReversed()) {
    const { type, column, startOffsetSeconds: start, endOffsetSeconds: end } = note;
    const isLong = type === Steps_Note_Type.HOLD || type === Steps_Note_Type.ROLL;
    // What was stepped on is gone, but a mine goes past.
    const goesPast = !isStep(note);
    if (!goesPast && (isLong ? end : start) < now) continue;
    const top = goesPast ? y(start) : Math.max(y(start), target);
    context.globalAlpha = note.fake ? 0.35 : 1;
    if (isLong) {
      context.fillStyle = sprites.ink(type === Steps_Note_Type.HOLD ? "hold" : "roll");
      context.beginPath();
      const round = size / 9;
      context.roundRect(x(column) - size * 0.26, top, size * 0.52, Math.max(y(end) - top, 0), [0, 0, round, round]);
      context.fill();
    }
    sprites.draw(context, column, lookOf(note), x(column), top);
    context.globalAlpha = 1;
  }
}

/** `lift-16` is a lift on a sixteenth, and `16` a step there. */
function lookOf({ type, quantization }: Steps_Note): string {
  if (type === Steps_Note_Type.MINE) return "mine";
  return type === Steps_Note_Type.LIFT ? `lift-${quantization}` : String(quantization);
}

/** Each kind of arrow, drawn once at one size. To copy a picture is much cheaper than to draw a shape. */
class Sprites {
  /** Of one lane, in real pixels. */
  readonly size: number;
  readonly #style: CSSStyleDeclaration;
  readonly #turns: (number | undefined)[];
  readonly #inks = new Map<string, string>();
  readonly #sprites = new Map<string, OffscreenCanvas>();

  constructor(canvas: HTMLCanvasElement, steps: Steps, size: number) {
    this.size = size;
    this.#style = getComputedStyle(canvas);
    this.#turns = directions(steps);
  }

  ink(name: string): string {
    return kept(this.#inks, name, () => this.#style.getPropertyValue(`--note-${name}`));
  }

  draw(context: CanvasRenderingContext2D, column: number, look: string, x: number, y: number) {
    const turn = look === "mine" ? 0 : this.#turns[column];
    const sprite = kept(this.#sprites, `${look} ${turn}`, () => this.#make(look, turn));
    context.drawImage(sprite, x - sprite.width / 2, y - sprite.height / 2);
  }

  #make(look: string, turn: number | undefined): OffscreenCanvas {
    const edge = Math.ceil(this.size);
    const sprite = new OffscreenCanvas(edge, edge);
    const context = sprite.getContext("2d");
    if (!context) return sprite;
    context.translate(edge / 2, edge / 2);
    context.rotate(((turn ?? 0) * Math.PI) / 180);
    context.scale(this.size * 0.46, this.size * 0.46);
    context.lineWidth = 0.12;
    context.lineJoin = "round";
    if (look === "mine") {
      for (const [radius, ink] of [
        [0.6, "mine"],
        [0.26, "line"],
      ] as const) {
        context.beginPath();
        context.arc(0, 0, radius, 0, 2 * Math.PI);
        context.fillStyle = this.ink(ink);
        context.fill();
      }
      return sprite;
    }
    const shape = turn === undefined ? NO_DIRECTION : ARROW;
    const lift = look.startsWith("lift-") ? look.slice("lift-".length) : undefined;
    context.fillStyle = this.ink(lift === undefined ? look : "line");
    context.fill(shape);
    if (look === "lit" || look === "target") return sprite;
    context.strokeStyle = this.ink(lift ?? "line");
    context.stroke(shape);
    return sprite;
  }
}

/** What the map has for the key. If it has nothing, `make` makes it. */
function kept<Value>(map: Map<string, Value>, key: string, make: () => Value): Value {
  const found = map.get(key);
  if (found !== undefined) return found;
  const made = make();
  map.set(key, made);
  return made;
}
