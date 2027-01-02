type SegmentsProps<Value extends string> = {
  /** What the choice is about, for a person who hears the page. */
  label: string;
  options: { value: Value; name: string }[];
  value: Value;
  onChange: (value: Value) => void;
};

/** One of a few, which are all in sight. */
export function Segments<Value extends string>({ label, options, value: chosen, onChange }: SegmentsProps<Value>) {
  return (
    <fieldset aria-label={label} className="flex w-fit flex-wrap rounded-md border border-input bg-card p-0.5">
      {options.map(({ value, name }) => (
        <button
          key={value}
          type="button"
          aria-pressed={value === chosen}
          onClick={() => onChange(value)}
          className="h-7.5 cursor-pointer rounded-sm px-2.5 font-display text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring aria-pressed:bg-primary aria-pressed:text-primary-foreground"
        >
          {name}
        </button>
      ))}
    </fieldset>
  );
}
