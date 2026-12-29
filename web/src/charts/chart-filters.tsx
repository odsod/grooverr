import type { RefObject } from "react";

import { type ChartSearch, readLevel } from "@/charts/search";
import { DelayedInput } from "@/components/ui/delayed-input";

type ChartFiltersProps = {
  value: ChartSearch;
  /** Gets only what changed, because another field can change before this one arrives. */
  onChange: (change: ChartSearch) => void;
  /** So that a shortcut can go to the search. */
  searchRef?: RefObject<HTMLInputElement | null>;
};

/** Which charts to show. A change counts when the typing stops. */
export function ChartFilters({ value, onChange, searchRef }: ChartFiltersProps) {
  return (
    <search className="flex flex-wrap items-center gap-2">
      <DelayedInput
        ref={searchRef}
        type="search"
        aria-label="Search charts"
        placeholder="Title, artist, pack or step artist"
        defaultValue={value.q ?? ""}
        onChange={(q) => onChange({ q })}
        className="min-w-40 flex-1"
      />
      <span className="flex items-center gap-2">
        Level
        <DelayedInput
          inputMode="numeric"
          aria-label="Lowest level"
          defaultValue={String(value.min ?? "")}
          onChange={(min) => onChange({ min: readLevel(min) })}
          className="w-14 text-center"
        />
        to
        <DelayedInput
          inputMode="numeric"
          aria-label="Highest level"
          defaultValue={String(value.max ?? "")}
          onChange={(max) => onChange({ max: readLevel(max) })}
          className="w-14 text-center"
        />
      </span>
    </search>
  );
}
