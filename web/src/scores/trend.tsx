type TrendProps = { points: { day: string; percent: number }[] };

/** Room above and below the line, in percent of a score. */
const MARGIN = 3;

/** How the typical score of a level went from day to day. */
export function Trend({ points }: TrendProps) {
  const [first, last] = [points[0], points.at(-1)];
  if (!first || !last || first === last)
    return <p className="text-xs text-muted-foreground">A trend shows after two days with a pass at this level.</p>;
  const percents = points.map(({ percent }) => percent);
  const [low, high] = [Math.min(...percents) - MARGIN, Math.max(...percents) + MARGIN];
  const [start, end] = [Date.parse(first.day), Date.parse(last.day)];
  const placed = points.map((point) => ({
    ...point,
    x: ((Date.parse(point.day) - start) / (end - start)) * 100,
    y: ((high - point.percent) / (high - low)) * 100,
  }));
  return (
    <figure aria-label="Typical score of each day">
      <figcaption className="text-xs text-muted-foreground">
        Typical score of each day, from the passed plays
      </figcaption>
      <div className="flex items-center gap-3 tabular-nums">
        <span>{format(first.percent)}</span>
        <div className="relative mx-1 h-14 flex-1">
          <svg
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden
            className="absolute size-full overflow-visible"
          >
            <polyline
              points={placed.map(({ x, y }) => `${x},${y}`).join(" ")}
              className="fill-none stroke-primary stroke-2"
              strokeLinejoin="round"
              strokeLinecap="round"
              vectorEffect="non-scaling-stroke"
            />
          </svg>
          <ul>
            {placed.map(({ day, percent, x, y }) => (
              // The place to point at is larger than the dot.
              <li
                key={day}
                title={`${day}: ${format(percent)}`}
                className="absolute grid size-6 -translate-1/2 place-items-center"
                style={{ left: `${x}%`, top: `${y}%` }}
              >
                <span className="size-2 rounded-full bg-primary ring-2 ring-card" />
                <span className="sr-only">
                  {day}: {format(percent)}
                </span>
              </li>
            ))}
          </ul>
        </div>
        <span className="font-medium">{format(last.percent)}</span>
      </div>
      <div className="flex justify-between text-xs text-muted-foreground tabular-nums">
        <span>{first.day}</span>
        <span>{last.day}</span>
      </div>
    </figure>
  );
}

function format(percent: number): string {
  return `${Math.round(percent)} %`;
}
