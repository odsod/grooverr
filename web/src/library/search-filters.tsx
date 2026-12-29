import { useSuspenseQuery } from "@tanstack/react-query";
import { cn } from "cn";
import { ChevronDownIcon } from "lucide-react";
import type { ReactNode } from "react";

import { meQuery } from "@/api/client";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { BPMS, hasFilter, keysOf, LENGTHS, type LibrarySearch, NO_FILTERS } from "@/library/search";

type SearchFiltersProps = { search: LibrarySearch; onChange: (change: LibrarySearch) => void };

const CHIP =
  "flex h-8 shrink-0 cursor-pointer items-center gap-1 rounded-md border border-input bg-card px-3 outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring aria-pressed:border-primary aria-pressed:bg-accent aria-pressed:text-accent-foreground";

/** What the songs and the charts must have. Each filter is set by itself, and shows what it is set to. */
export function SearchFilters({ search, onChange }: SearchFiltersProps) {
  const { data: me } = useSuspenseQuery(meQuery);
  const { min, max, bpm, length, played, heart } = search;
  return (
    <div role="toolbar" aria-label="Filters" className="flex gap-2 overflow-x-auto p-0.5">
      <LevelFilter min={min} max={max} onChange={onChange} />
      <Choice name="BPM" options={BPMS} value={bpm} onChange={(next) => onChange({ bpm: next })} />
      <Choice name="Length" options={LENGTHS} value={length} onChange={(next) => onChange({ length: next })} />
      {/* A user without a player has played nothing, and has no hearts. */}
      {me.player !== "" && (
        <>
          <Choice name="Played" options={PLAYED} value={played} onChange={(next) => onChange({ played: next })} />
          <button
            type="button"
            aria-pressed={heart === true}
            className={CHIP}
            onClick={() => onChange({ heart: heart ? undefined : true })}
          >
            Hearts
          </button>
        </>
      )}
      {hasFilter(search) && (
        <button
          type="button"
          className="shrink-0 cursor-pointer px-2 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
          onClick={() => onChange(NO_FILTERS)}
        >
          Clear
        </button>
      )}
    </div>
  );
}

const PLAYED = { no: { name: "Not played" }, yes: { name: "Played" } };

function Chip({ isSet, children }: { isSet: boolean; children: ReactNode }) {
  return (
    <DropdownMenuTrigger aria-pressed={isSet} className={CHIP}>
      {children}
      <ChevronDownIcon className="size-4" />
    </DropdownMenuTrigger>
  );
}

type ChoiceProps<Key extends string> = {
  name: string;
  options: Record<Key, { name: string }>;
  value: Key | undefined;
  onChange: (value: Key | undefined) => void;
};

function Choice<Key extends string>({ name, options, value, onChange }: ChoiceProps<Key>) {
  const keys = keysOf(options);
  return (
    <DropdownMenu>
      <Chip isSet={value !== undefined}>{value === undefined ? name : options[value].name}</Chip>
      <DropdownMenuContent align="start">
        <DropdownMenuRadioGroup
          value={value ?? ""}
          onValueChange={(next) => onChange(keys.find((key) => key === next))}
        >
          <DropdownMenuRadioItem value="">Any</DropdownMenuRadioItem>
          {keys.map((key) => (
            <DropdownMenuRadioItem key={key} value={key}>
              {options[key].name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Few charts are above the last one. */
const LEVELS = Array.from({ length: 20 }, (_, index) => index + 1);

type LevelFilterProps = Pick<LibrarySearch, "min" | "max"> & { onChange: (change: LibrarySearch) => void };

/** One press is one level. A press on another one makes it a range, and the next press starts again. */
function LevelFilter({ min, max, onChange }: LevelFilterProps) {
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
      <Chip isSet={isSet}>{isSet ? `Level ${range}` : "Level"}</Chip>
      <DropdownMenuContent align="start" className="w-64">
        <p className="px-2 py-1 text-muted-foreground">Press one level, or two for a range.</p>
        <div className="grid grid-cols-5 gap-1 p-1">
          {LEVELS.map((level) => (
            <DropdownMenuItem
              key={level}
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
