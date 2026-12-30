type WeeklyLineProps = {
  /** Each week, oldest first. */
  values: readonly number[];
  /** What the line shows, for a person who hears the page. */
  label: string;
};

/** The changes of a number from week to week, as a calm line. It is as wide as its place. */
export function WeeklyLine({ values, label }: WeeklyLineProps) {
  if (values.length === 0) return null;
  const width = 64;
  const height = 16;
  const margin = 2;
  const high = Math.max(...values);
  const low = Math.min(...values);
  const span = high - low;
  const place = (value: number, index: number) => ({
    x: values.length === 1 ? width / 2 : (index / (values.length - 1)) * width,
    y: span === 0 ? height / 2 : margin + ((high - value) / span) * (height - 2 * margin),
  });
  const placed = values.map(place);
  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={`${label}, oldest first: ${values.join(", ")}`}
      className="h-4 w-full overflow-visible text-muted-foreground"
    >
      {placed.length === 1 ? (
        <circle cx={placed[0]?.x} cy={placed[0]?.y} r={1.5} className="fill-current" />
      ) : (
        <polyline
          points={placed.map(({ x, y }) => `${x},${y}`).join(" ")}
          className="fill-none stroke-current stroke-2"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      )}
    </svg>
  );
}
