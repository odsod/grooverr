type ResultTabsProps<T extends string> = {
  /** `total` is not set if it is not known, or says nothing. A tab with none is hidden. */
  tabs: readonly { type: T; name: string; total: number | undefined }[];
  value: T;
  onChange: (type: T) => void;
};

/** What a search found, by type. */
export function ResultTabs<T extends string>({ tabs, value, onChange }: ResultTabsProps<T>) {
  return (
    <div role="tablist" aria-label="Results" className="flex shrink-0 gap-2 overflow-x-auto p-0.5">
      {tabs
        .filter(({ type, total }) => type === value || total !== 0)
        .map(({ type, name, total }) => (
          <button
            key={type}
            type="button"
            role="tab"
            aria-selected={type === value}
            onClick={() => onChange(type)}
            className="shrink-0 cursor-pointer rounded-full border border-input bg-card px-3 py-1 whitespace-nowrap md:px-4 font-display outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring aria-selected:border-primary aria-selected:bg-primary aria-selected:text-primary-foreground"
          >
            {name} <span className="tabular-nums opacity-80">{total?.toLocaleString("en")}</span>
          </button>
        ))}
    </div>
  );
}
