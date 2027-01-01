import { cn } from "cn";
import { ChevronDownIcon, XIcon } from "lucide-react";
import { type ReactNode, useId } from "react";

import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import type { LevelRange } from "@/songs/levels";

const CHIP =
  "flex h-8 shrink-0 cursor-pointer items-center gap-1 rounded-md border border-input bg-card px-3 outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring aria-pressed:border-primary aria-pressed:bg-accent aria-pressed:text-accent-foreground";

type FiltersProps = {
  children: ReactNode;
  /** Takes all filters away. Not set if none is set. */
  onClear: (() => void) | undefined;
  /** For an area of its own: all are in sight. Else they stay on one line, which scrolls. */
  wraps?: boolean;
};

/** What a list must have. Each filter is set by itself, and shows what it is set to. */
export function Filters({ children, onClear, wraps = false }: FiltersProps) {
  return (
    <div
      role="toolbar"
      aria-label="Filters"
      className={cn(
        "flex items-center gap-2 p-0.5",
        wraps
          ? "flex-wrap"
          : // The end fades on a phone, where there is more than fits.
            "overflow-x-auto max-md:mask-r-from-90% max-md:pr-10",
      )}
    >
      {children}
      {onClear && (
        <button
          type="button"
          className="shrink-0 cursor-pointer px-2 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
          onClick={onClear}
        >
          Clear
        </button>
      )}
    </div>
  );
}

function MenuChip({ isSet, children }: { isSet: boolean; children: ReactNode }) {
  return (
    <DropdownMenuTrigger aria-pressed={isSet} className={CHIP}>
      {children}
      <ChevronDownIcon className="size-4" />
    </DropdownMenuTrigger>
  );
}

type ToggleFilterProps = { name: string; isOn: boolean; onChange: (isOn: boolean) => void };

export function ToggleFilter({ name, isOn, onChange }: ToggleFilterProps) {
  return (
    <button type="button" aria-pressed={isOn} className={CHIP} onClick={() => onChange(!isOn)}>
      {name}
    </button>
  );
}

type ChoiceFilterProps<Value extends string> = {
  name: string;
  options: readonly { value: Value; name: string }[];
  value: Value | undefined;
  onChange: (value: Value | undefined) => void;
};

/** One of some options, or any. Not there if there is nothing to choose. */
export function ChoiceFilter<Value extends string>({ name, options, value, onChange }: ChoiceFilterProps<Value>) {
  if (options.length === 0 && value === undefined) return null;
  return (
    <DropdownMenu>
      <MenuChip isSet={value !== undefined}>
        {value === undefined ? name : (options.find((option) => option.value === value)?.name ?? value)}
      </MenuChip>
      <DropdownMenuContent
        align="start"
        className="max-h-(--radix-dropdown-menu-content-available-height) overflow-y-auto"
      >
        <DropdownMenuRadioGroup
          value={value ?? ""}
          onValueChange={(next) => onChange(options.find((option) => option.value === next)?.value)}
        >
          <DropdownMenuRadioItem value="">Any</DropdownMenuRadioItem>
          {options.map((option) => (
            <DropdownMenuRadioItem key={option.value} value={option.value}>
              {option.name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

type NameFilterProps = {
  name: string;
  options: readonly { value: string; name: string }[];
  value: string | undefined;
  onChange: (value: string | undefined) => void;
};

/** One of hundreds: some letters find it. The list is that of the browser. */
export function NameFilter({ name, options, value, onChange }: NameFilterProps) {
  const id = useId();
  if (options.length === 0) return null;
  const chosen = options.find((option) => option.value === value)?.name ?? "";
  return (
    <>
      <Input
        // Another choice can come from a label or a link.
        key={chosen}
        list={id}
        aria-label={name}
        placeholder={name}
        defaultValue={chosen}
        onChange={({ target }) => {
          const next = options.find((option) => option.name === target.value)?.value;
          if (next !== undefined || (target.value === "" && value !== undefined)) onChange(next);
        }}
        className="h-8 w-40"
      />
      <datalist id={id}>
        {options.map((option) => (
          <option key={option.value} value={option.name}>
            {option.name}
          </option>
        ))}
      </datalist>
    </>
  );
}

type FilterLabelsProps = { labels: { text: string; onRemove: () => void }[] };

/** The filters that are on. One press takes one away. */
export function FilterLabels({ labels }: FilterLabelsProps) {
  if (labels.length === 0) return null;
  return (
    <ul aria-label="Filters that are on" className="flex flex-wrap gap-2">
      {labels.map(({ text, onRemove }) => (
        <li key={text} className="max-w-full">
          <button
            type="button"
            aria-label={`Take “${text}” away`}
            onClick={onRemove}
            className="flex h-7 max-w-full cursor-pointer items-center gap-1 rounded-full border border-primary bg-accent px-3 text-accent-foreground outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring"
          >
            <span className="truncate">{text}</span>
            <XIcon className="size-4 shrink-0" />
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Few charts are above it. */
const LAST_LEVEL = 20;

type LevelFilterProps = LevelRange & {
  name?: string;
  /** The first level to choose. */
  first?: number;
  onChange: (range: LevelRange) => void;
};

/** One press is one level. A press on another one makes it a range, and the next press starts again. */
export function LevelFilter({ name = "Level", first = 1, min, max, onChange }: LevelFilterProps) {
  const levels = Array.from({ length: LAST_LEVEL - first + 1 }, (_, index) => first + index);
  const isSet = min !== undefined || max !== undefined;
  const isOne = isSet && min === max;
  const press = (level: number) => {
    if (!isOne || min === undefined) onChange({ min: level, max: level });
    else if (level === min) onChange({ min: undefined, max: undefined });
    else onChange({ min: Math.min(min, level), max: Math.max(min, level) });
  };
  const range = isOne ? min : [min ?? "0", max ?? ""].join("–");
  return (
    <DropdownMenu>
      <MenuChip isSet={isSet}>{isSet ? `${name} ${range}` : name}</MenuChip>
      <DropdownMenuContent align="start" className="w-64">
        <p className="px-2 py-1 text-muted-foreground">Press one level, or two for a range.</p>
        <div className="grid grid-cols-5 gap-1 p-1">
          {levels.map((level) => (
            <DropdownMenuItem
              key={level}
              role="menuitemcheckbox"
              aria-checked={isSet && level >= (min ?? 0) && level <= (max ?? Infinity)}
              // It stays open for the second press.
              onSelect={(event) => {
                event.preventDefault();
                press(level);
              }}
              className={cn(
                "justify-center font-display text-base tabular-nums",
                isSet &&
                  level >= (min ?? 0) &&
                  level <= (max ?? Infinity) &&
                  "bg-primary text-primary-foreground focus:bg-primary focus:text-primary-foreground",
              )}
            >
              {level}
            </DropdownMenuItem>
          ))}
        </div>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
