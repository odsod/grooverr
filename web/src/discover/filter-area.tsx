import { ChoiceFilter, Filters, LevelFilter, NameFilter, ToggleFilter } from "@/components/filters";
import { type DiscoverSearch, isNarrowed, NO_FILTERS, SIZES, STEPS_TYPES, TAGS } from "@/discover/search";
import { ANYONE, resultsOf, useEvents, useStepArtists } from "@/discover/use-catalogue";
import { Indexer_Provides } from "@/gen/api/grooverr/v1/indexer_pb";
import { keysOf } from "@/library/search";
import { useSitePlayers } from "@/players/use-site-players";
import { useSites } from "@/settings/use-sites";

/** The first simfiles of StepMania are from this year. */
const FIRST_YEAR = 2001;

/** The newest first. */
function yearOptions(word: string) {
  const count = new Date().getFullYear() - FIRST_YEAR + 1;
  return Array.from({ length: count }, (_, index) => String(FIRST_YEAR + count - 1 - index)).map((year) => ({
    value: year,
    name: `${word} ${year}`,
  }));
}

function yearOf(year: string | undefined): number | undefined {
  return year === undefined ? undefined : Number(year);
}

function optionsOf(all: { path: string; displayName: string }[]) {
  return all.map(({ path, displayName }) => ({ value: path, name: displayName }));
}

type FilterAreaProps = {
  search: DiscoverSearch;
  onChange: (change: DiscoverSearch) => void;
};

/** All filters of Discover, the same for each tab. */
export function FilterArea({ search, onChange }: FilterAreaProps) {
  const { event, artist, tag, player, min, max, type, site, from, to, size, missing } = search;
  const { data: sites = [] } = useSites();
  const events = resultsOf(useEvents().data);
  const artists = resultsOf(useStepArtists().data);
  const players = useSitePlayers(undefined).data?.results ?? [];
  return (
    <Filters wraps onClear={isNarrowed(search) ? () => onChange(NO_FILTERS) : undefined}>
      <NameFilter
        name="Event"
        options={optionsOf(events)}
        value={event}
        onChange={(next) => onChange({ event: next })}
      />
      <NameFilter
        name="Step artist"
        options={optionsOf(artists)}
        value={artist}
        onChange={(next) => onChange({ artist: next })}
      />
      <ChoiceFilter
        name="Tag"
        options={TAGS.map((value) => ({ value, name: value }))}
        value={tag}
        onChange={(next) => onChange({ tag: next })}
      />
      {players.length > 0 && (
        <ChoiceFilter
          name="Played by"
          options={optionsOf([ANYONE, ...players])}
          value={player}
          onChange={(next) => onChange({ player: next })}
        />
      )}
      <LevelFilter min={min} max={max} onChange={onChange} />
      <ChoiceFilter
        name="Steps"
        options={keysOf(STEPS_TYPES).map((value) => ({ value, name: STEPS_TYPES[value].name }))}
        value={type}
        onChange={(next) => onChange({ type: next })}
      />
      <ChoiceFilter
        name="Available on"
        options={optionsOf(
          sites.filter(({ enabled, provides }) => enabled && provides.includes(Indexer_Provides.RELEASES)),
        )}
        value={site}
        onChange={(next) => onChange({ site: next })}
      />
      <ChoiceFilter
        name="Published from"
        options={yearOptions("From")}
        value={from?.toString()}
        onChange={(next) => onChange({ from: yearOf(next) })}
      />
      <ChoiceFilter
        name="Published until"
        options={yearOptions("Until")}
        value={to?.toString()}
        onChange={(next) => onChange({ to: yearOf(next) })}
      />
      <ChoiceFilter
        name="Number of songs"
        options={keysOf(SIZES).map((value) => ({ value, name: SIZES[value].name }))}
        value={size}
        onChange={(next) => onChange({ size: next })}
      />
      <ToggleFilter
        name="Not in my library"
        isOn={missing === true}
        onChange={(isOn) => onChange({ missing: isOn || undefined })}
      />
    </Filters>
  );
}
