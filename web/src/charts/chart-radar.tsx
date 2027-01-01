import { cn } from "cn";
import { useId, useState } from "react";

import { type Axis, pointOf, RADIUS, radarOf } from "@/charts/radar";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";

/** The place of each axis around the shape, in the same order. */
const PLACES = [
  "col-span-3 col-start-1 row-start-1 text-center",
  "col-start-3 row-start-2 self-center text-left",
  "col-start-3 row-start-3 self-center text-left",
  "col-span-3 col-start-1 row-start-4 text-center",
  "col-start-1 row-start-3 self-center text-right",
  "col-start-1 row-start-2 self-center text-right",
];

/** The axis whose popup is open. One that a person only points at closes when the mouse leaves. */
type Open = { name: string; isPressed: boolean };

/** The Grooverr Radar: what a chart is about, as one shape. */
export function ChartRadar({ chart }: { chart: Chart }) {
  const [open, setOpen] = useState<Open>();
  const axes = radarOf(chart);
  if (!axes)
    return (
      <p className="text-muted-foreground">
        {chart.stats ? "This chart has no steps." : "The steps of this chart are not counted."}
      </p>
    );
  return (
    <div className="grid grid-cols-[1fr_minmax(0,9.5rem)_1fr] grid-rows-[auto_1fr_1fr_auto] gap-x-2 gap-y-1">
      <Shape axes={axes} />
      <dl aria-label="Grooverr Radar" className="contents">
        {axes.map((axis, index) => (
          <div key={axis.name} className={PLACES[index]}>
            <dt>
              <AxisName
                axis={axis}
                isLow={isLowAxis(index)}
                open={open?.name === axis.name ? open : undefined}
                onOpen={setOpen}
              />
            </dt>
            <dd className="text-xs whitespace-nowrap text-muted-foreground tabular-nums">{axis.text}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

/** The axes of the lower half: Holds, Jumps and Twist. */
function isLowAxis(index: number): boolean {
  return pointOf(index, 1).y > 0;
}

type AxisNameProps = { axis: Axis; isLow: boolean; open: Open | undefined; onOpen: (open: Open | undefined) => void };

/** The name of an axis, with a popup that explains it. A mouse opens it by pointing, and all else by a press. */
function AxisName({ axis: { name, explanation, counts }, isLow, open, onOpen }: AxisNameProps) {
  const description = useId();
  return (
    <Popover
      open={open !== undefined}
      onOpenChange={(isOpen) => onOpen(isOpen ? { name, isPressed: true } : undefined)}
    >
      <PopoverTrigger
        aria-describedby={description}
        className="cursor-pointer rounded-sm font-display text-sm outline-none hover:text-primary focus-visible:ring-2 focus-visible:ring-ring"
        onPointerEnter={({ pointerType }) => {
          if (pointerType === "mouse" && !open) onOpen({ name, isPressed: false });
        }}
        onPointerLeave={() => {
          if (open && !open.isPressed) onOpen(undefined);
        }}
        onClick={(event) => {
          if (!open || open.isPressed) return;
          // It is open already, so the press keeps it.
          event.preventDefault();
          onOpen({ name, isPressed: true });
        }}
      >
        {name}
      </PopoverTrigger>
      {/* A screen reader reads it with the name, so the focus can stay there. */}
      <span id={description} hidden>
        {explanation} {counts}.
      </span>
      {/* Away from the shape, and below the value of a low axis, so that both stay visible. */}
      <PopoverContent
        side={isLow ? "bottom" : "top"}
        sideOffset={isLow ? 24 : 4}
        className="grid gap-2"
        onOpenAutoFocus={(event) => event.preventDefault()}
        onCloseAutoFocus={(event) => event.preventDefault()}
      >
        <p>{explanation}</p>
        <p className="text-muted-foreground tabular-nums">{counts}</p>
      </PopoverContent>
    </Popover>
  );
}

/** The drawing. The text beside it says the same, so a screen reader does not need it. */
function Shape({ axes }: { axes: Axis[] }) {
  const known = axes.flatMap(({ name, share }, index) =>
    share === undefined ? [] : [{ name, share, ...pointOf(index, share) }],
  );
  const shape = pointsText(known);
  const line = "stroke-primary stroke-2";
  return (
    <svg
      aria-hidden
      data-testid="radar"
      viewBox={`${-RADIUS} ${-RADIUS - 6} ${2 * RADIUS} ${2 * RADIUS + 12}`}
      className="col-start-2 row-span-2 row-start-2 w-full"
    >
      {[0, 0.5, 1].map((share) => (
        <polygon
          key={share}
          points={pointsText(axes.map((_, index) => pointOf(index, share)))}
          className="fill-none stroke-border"
        />
      ))}
      {axes.map(({ name, share }, index) => {
        const [from, to] = [pointOf(index, 0), pointOf(index, 1)];
        return (
          <line
            key={name}
            x1={from.x}
            y1={from.y}
            x2={to.x}
            y2={to.y}
            strokeDasharray={share === undefined ? "4 5" : undefined}
            className="stroke-border"
          />
        );
      })}
      {known.length === axes.length ? (
        <polygon points={shape} strokeLinejoin="round" className={cn(line, "fill-primary/25")} />
      ) : (
        <polyline points={shape} strokeLinejoin="round" className={cn(line, "fill-none")} />
      )}
      {known
        .filter(({ share }) => share > 0)
        .map(({ name, x, y }) => (
          <circle key={name} cx={x} cy={y} r={4.5} className="fill-primary stroke-card stroke-2" />
        ))}
    </svg>
  );
}

function pointsText(points: { x: number; y: number }[]): string {
  return points.map(({ x, y }) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
}
