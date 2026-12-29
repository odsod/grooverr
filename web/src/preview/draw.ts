import { type Steps, type Steps_Note, Steps_Note_Type } from "@/gen/api/grooverr/v1/steps_pb";
import { directions } from "@/preview/notes";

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

/** Draws the arrows as they are now. The targets are at the top. */
export function draw(canvas: HTMLCanvasElement, { steps, now, speed }: Scene) {
  const context = canvas.getContext("2d");
  if (!context) return;
  const scale = window.devicePixelRatio;
  const [width, height] = [canvas.clientWidth, canvas.clientHeight];
  const [realWidth, realHeight] = [Math.round(width * scale), Math.round(height * scale)];
  if (canvas.width !== realWidth || canvas.height !== realHeight) {
    canvas.width = realWidth;
    canvas.height = realHeight;
  }
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width, height);

  const style = getComputedStyle(canvas);
  const ink = (name: string) => style.getPropertyValue(`--note-${name}`);
  const size = Math.min(width / steps.columnCount, 72);
  const left = (width - size * steps.columnCount) / 2;
  const target = size * 0.75;
  const turns = directions(steps);
  const x = (column: number) => left + size * (column + 0.5);
  const y = (seconds: number) => target + (seconds - now) * (speed / 60) * size;

  const arrow = (column: number, at: number, paint: () => void) => {
    const turn = turns[column];
    context.save();
    context.translate(x(column), at);
    context.rotate(((turn ?? 0) * Math.PI) / 180);
    context.scale(size * 0.46, size * 0.46);
    context.lineWidth = 0.12;
    context.lineJoin = "round";
    paint();
    context.restore();
  };
  const shape = (column: number) => (turns[column] === undefined ? NO_DIRECTION : ARROW);

  const isLit = (column: number) =>
    steps.notes.some(
      (note) =>
        note.column === column &&
        isStep(note) &&
        note.startOffsetSeconds <= now &&
        now < Math.max(note.startOffsetSeconds + LIT, note.endOffsetSeconds),
    );
  for (let column = 0; column < steps.columnCount; column += 1) {
    arrow(column, target, () => {
      context.fillStyle = ink(isLit(column) ? "lit" : "target");
      context.fill(shape(column));
    });
  }

  // The last first, so that the next step is on top.
  for (const note of steps.notes.toReversed()) {
    const { type, column, startOffsetSeconds: start, endOffsetSeconds: end } = note;
    const isLong = type === Steps_Note_Type.HOLD || type === Steps_Note_Type.ROLL;
    // What was stepped on is gone, but a mine goes past.
    const goesPast = !isStep(note);
    if (y(start) > height + size || (goesPast ? y(start) < -size : (isLong ? end : start) < now)) continue;
    const top = goesPast ? y(start) : Math.max(y(start), target);
    context.globalAlpha = note.fake ? 0.35 : 1;
    if (isLong) {
      context.fillStyle = ink(type === Steps_Note_Type.HOLD ? "hold" : "roll");
      context.beginPath();
      context.roundRect(x(column) - size * 0.26, top, size * 0.52, Math.max(y(end) - top, 0), [0, 0, 8, 8]);
      context.fill();
    }
    arrow(column, top, () => {
      if (type === Steps_Note_Type.MINE) {
        context.beginPath();
        context.arc(0, 0, 0.6, 0, 2 * Math.PI);
        context.fillStyle = ink("mine");
        context.fill();
        context.beginPath();
        context.arc(0, 0, 0.26, 0, 2 * Math.PI);
        context.fillStyle = ink("line");
        context.fill();
        return;
      }
      context.fillStyle = ink(type === Steps_Note_Type.LIFT ? "line" : String(note.quantization));
      context.strokeStyle = ink(type === Steps_Note_Type.LIFT ? String(note.quantization) : "line");
      context.fill(shape(column));
      context.stroke(shape(column));
    });
    context.globalAlpha = 1;
  }
}

/** A player must do something at this note. */
function isStep({ type, fake }: Steps_Note): boolean {
  return type !== Steps_Note_Type.MINE && !fake;
}
