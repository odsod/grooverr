import { useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { ChoiceFilter, Filters, LevelFilter, ToggleFilter } from "@/components/filters";
import { useNames } from "@/discover/use-catalogue";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import {
  BITRATES,
  BPMS,
  FORMATS,
  hasFilter,
  keysOf,
  LENGTHS,
  type LibrarySearch,
  LOWEST_MOVEMENT,
  NO_FILTERS,
  SIMFILES,
  SYNCS,
} from "@/library/search";
import { useSongFolders } from "@/settings/use-song-folders";
import { usePlayStyle } from "@/songs/play-style";

type SearchFiltersProps = {
  /** The packs whose events and tags there are to choose. */
  packs: Pack[];
  search: LibrarySearch;
  onChange: (change: LibrarySearch) => void;
};

/** What the songs and the charts must have, or their pack. The tab of the packs has only the filters that a pack can fit. */
export function SearchFilters({ packs, search, onChange }: SearchFiltersProps) {
  const { data: me } = useSuspenseQuery(meQuery);
  const names = useNames();
  const { data: songFolders } = useSongFolders();
  const { stepsType } = usePlayStyle();
  const {
    min,
    max,
    likeMin,
    likeMax,
    bpm,
    length,
    played,
    sync,
    format,
    bitrate,
    simfile,
    heart,
    event,
    tag,
    folder,
    show,
  } = search;
  const events = [...new Set(packs.flatMap((pack) => pack.event || []))].map((value) => ({
    value,
    name: names.event(value),
  }));
  const tags = [...new Set(packs.flatMap((pack) => pack.tags))].toSorted().map((value) => ({ value, name: value }));
  return (
    <Filters onClear={hasFilter(search) ? () => onChange(NO_FILTERS) : undefined}>
      {show !== "packs" && (
        <>
          <LevelFilter min={min} max={max} onChange={onChange} />
          {/* Doubles have no such rating. */}
          {stepsType === StepsType.DANCE_SINGLE && (
            <LevelFilter
              name="Plays like"
              first={LOWEST_MOVEMENT}
              min={likeMin}
              max={likeMax}
              onChange={(range) => onChange({ likeMin: range.min, likeMax: range.max })}
            />
          )}
          <ChoiceFilter name="BPM" options={optionsOf(BPMS)} value={bpm} onChange={(next) => onChange({ bpm: next })} />
          <ChoiceFilter
            name="Length"
            options={optionsOf(LENGTHS)}
            value={length}
            onChange={(next) => onChange({ length: next })}
          />
          {show !== "charts" && (
            <>
              <ChoiceFilter
                name="Sync"
                options={optionsOf(SYNCS)}
                value={sync}
                onChange={(next) => onChange({ sync: next })}
              />
              <ChoiceFilter
                name="Music"
                options={optionsOf(FORMATS)}
                value={format}
                onChange={(next) => onChange({ format: next })}
              />
              <ChoiceFilter
                name="Bitrate"
                options={optionsOf(BITRATES)}
                value={bitrate}
                onChange={(next) => onChange({ bitrate: next })}
              />
              <ChoiceFilter
                name="Simfile"
                options={optionsOf(SIMFILES)}
                value={simfile}
                onChange={(next) => onChange({ simfile: next })}
              />
            </>
          )}
          {/* A user without a player has played nothing. */}
          {me.player !== "" && (
            <ChoiceFilter
              name="Played"
              options={PLAYED}
              value={played}
              onChange={(next) => onChange({ played: next })}
            />
          )}
        </>
      )}
      {me.player !== "" && (
        <ToggleFilter name="Hearts" isOn={heart === true} onChange={(isOn) => onChange({ heart: isOn || undefined })} />
      )}
      <ChoiceFilter
        name="Event"
        options={events.toSorted((a, b) => a.name.localeCompare(b.name, "en", { numeric: true }))}
        value={event}
        onChange={(next) => onChange({ event: next })}
      />
      {songFolders.length > 1 && (
        <ChoiceFilter
          name="Song folder"
          options={songFolders.map(({ path, displayName }) => ({ value: path, name: displayName }))}
          value={folder}
          onChange={(next) => onChange({ folder: next })}
        />
      )}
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
