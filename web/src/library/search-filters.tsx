import { useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { ChoiceFilter, Filters, LevelFilter, ToggleFilter } from "@/components/filters";
import { useEventNames } from "@/discover/use-catalogue";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { BPMS, hasFilter, keysOf, LENGTHS, type LibrarySearch, NO_FILTERS } from "@/library/search";

type SearchFiltersProps = {
  /** The packs whose events and tags there are to choose. */
  packs: Pack[];
  search: LibrarySearch;
  onChange: (change: LibrarySearch) => void;
};

/** What the songs and the charts must have, or their pack. The tab of the packs has only the filters for packs. */
export function SearchFilters({ packs, search, onChange }: SearchFiltersProps) {
  const { data: me } = useSuspenseQuery(meQuery);
  const nameOf = useEventNames();
  const { min, max, bpm, length, played, heart, event, tag, show } = search;
  const events = [...new Set(packs.flatMap((pack) => pack.event || []))].map((value) => ({
    value,
    name: nameOf(value),
  }));
  const tags = [...new Set(packs.flatMap((pack) => pack.tags))].toSorted().map((value) => ({ value, name: value }));
  return (
    <Filters onClear={hasFilter(search) ? () => onChange(NO_FILTERS) : undefined}>
      {show !== "packs" && (
        <>
          <LevelFilter min={min} max={max} onChange={onChange} />
          <ChoiceFilter name="BPM" options={optionsOf(BPMS)} value={bpm} onChange={(next) => onChange({ bpm: next })} />
          <ChoiceFilter
            name="Length"
            options={optionsOf(LENGTHS)}
            value={length}
            onChange={(next) => onChange({ length: next })}
          />
          {/* A user without a player has played nothing, and has no hearts. */}
          {me.player !== "" && (
            <>
              <ChoiceFilter
                name="Played"
                options={PLAYED}
                value={played}
                onChange={(next) => onChange({ played: next })}
              />
              <ToggleFilter
                name="Hearts"
                isOn={heart === true}
                onChange={(isOn) => onChange({ heart: isOn || undefined })}
              />
            </>
          )}
        </>
      )}
      <ChoiceFilter
        name="Event"
        options={events.toSorted((a, b) => a.name.localeCompare(b.name, "en", { numeric: true }))}
        value={event}
        onChange={(next) => onChange({ event: next })}
      />
      <ChoiceFilter name="Tag" options={tags} value={tag} onChange={(next) => onChange({ tag: next })} />
    </Filters>
  );
}

const PLAYED = [
  { value: "no", name: "Not played" },
  { value: "yes", name: "Played" },
] as const;

function optionsOf<Key extends string>(options: Record<Key, { name: string }>) {
  return keysOf(options).map((value) => ({ value, name: options[value].name }));
}
