import { useRef } from "react";

import { counted } from "@/components/counted";
import { Few } from "@/components/few";
import { FilterLabels } from "@/components/filters";
import { PacksLink } from "@/components/pack-row";
import { ListBox } from "@/components/page";
import { ResultTabs } from "@/components/result-tabs";
import { Select } from "@/components/select";
import { CARDS, EventCards } from "@/discover/event-card";
import { OpenedEvent } from "@/discover/event-list";
import { FilterArea } from "@/discover/filter-area";
import { activeEvents } from "@/discover/format";
import { KindList, useKindLists } from "@/discover/kind-list";
import { Nothing } from "@/discover/nothing";
import { OpenedPlayer } from "@/discover/player-list";
import type { Opened } from "@/discover/publication-list";
import {
  ANYBODY,
  type DiscoverSearch,
  filterOf,
  isNarrowed,
  type Kind,
  kindsOf,
  labelsOf,
  leavesOutUnknown,
  type Order,
  orderOf,
  ordersOf,
} from "@/discover/search";
import { TagLinks } from "@/discover/tag-links";
import { Unreachable } from "@/discover/unreachable";
import { resultsOf, useCatalogue, useCounts, useNames } from "@/discover/use-catalogue";

const KINDS: Record<Kind, { name: string; one: string }> = {
  events: { name: "Events", one: "event" },
  packs: { name: "Packs", one: "pack" },
  songs: { name: "Songs", one: "song" },
  artists: { name: "Step artists", one: "step artist" },
  players: { name: "Players", one: "player" },
};

type ResultsProps = {
  search: DiscoverSearch;
  /** The paths of the sites that are off. */
  off: string[];
  opened: Opened;
  /** The area with all filters is open. */
  hasFilterArea: boolean;
  onChange: (change: DiscoverSearch) => void;
};

/** What fits the words and the filters, with a tab for each kind. The tabs, the filters and the order are three controls. */
export function Results({ search, off, opened, hasFilterArea, onChange }: ResultsProps) {
  const names = useNames();
  const box = useRef<HTMLDivElement>(null);
  const { lists, totals, unreachable } = useKindLists({ search, off });
  const { reading, down } = useCatalogue();
  const kinds = kindsOf(search);
  const { show: asked = "all", q, event, tag, player } = search;
  const show = asked === "all" || kinds.includes(asked) ? asked : "all";
  const tabs = [
    { type: "all" as const, name: "All", total: undefined },
    ...kinds.map((kind) => {
      // Nobody is watched at first, and this tab is where that starts.
      const isStart = kind === "players" && q === undefined && totals.players === 0;
      return { type: kind, name: KINDS[kind].name, total: isStart ? undefined : totals[kind] };
    }),
  ];
  const isEmpty = show === "all" && kinds.every((kind) => totals[kind] === 0);
  // Without words and filters, only the events that matter now show.
  const active = isNarrowed(search) ? undefined : activeEvents(resultsOf(lists.events.data)).slice(0, CARDS);
  const list = { lists, search, off, opened, onChange };
  return (
    <>
      {hasFilterArea && <FilterArea search={search} onChange={onChange} />}
      <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
        <ResultTabs tabs={tabs} value={show} onChange={(next) => onChange({ show: next })} />
        {q !== undefined && kinds.includes("songs") && totals.songs === undefined && (
          <output className="animate-pulse text-muted-foreground">Asking the sites for songs…</output>
        )}
      </div>
      <FilterLabels
        labels={labelsOf(search, names).map(({ text, without }) => ({
          text,
          onRemove: () => onChange(without),
        }))}
      />
      {event !== undefined && <OpenedEvent path={event} />}
      {player !== undefined && player !== ANYBODY && <OpenedPlayer path={player} />}
      {/* The page says the others for each list. */}
      <Unreachable sites={unreachable.filter((site) => !reading.includes(site) && !down.includes(site))} />
      {leavesOutUnknown(search) && show !== "events" && (
        <p className="text-muted-foreground">A pack or song is left out if no site knows this about it.</p>
      )}
      {show === "songs" && (event ?? tag) !== undefined && <SongsKnown search={{ event, tag }} />}
      {show === "all" && !isNarrowed(search) && <TagLinks />}
      {/* Another list starts at its top. The order is a control in it, and must keep the focus. */}
      <ListBox ref={box} key={JSON.stringify({ ...search, pack: undefined, song: undefined, order: undefined })}>
        {show !== "all" && (
          <>
            <ListHead
              total={totals[show]}
              name={KINDS[show].one}
              orders={ordersOf(show, search, off)}
              order={orderOf(show, search, off).value}
              onOrder={(order) => {
                box.current?.scrollTo({ top: 0 });
                onChange({ order });
              }}
            />
            <KindList kind={show} isShort={false} {...list} />
          </>
        )}
        {isEmpty && (
          <div className="p-3 text-muted-foreground">
            <Nothing
              kind={kinds.includes("packs") ? "packs" : (kinds[0] ?? "packs")}
              search={search}
              onChange={onChange}
            />
          </div>
        )}
        {show === "all" &&
          kinds.map((kind) => {
            const onAll = () => onChange({ show: kind });
            if (kind === "events" && active && totals.events !== undefined)
              return (
                active.length > 0 && (
                  <Few key={kind} name="Active events" total={totals.events} shown={active.length} onAll={onAll}>
                    <EventCards events={active} />
                  </Few>
                )
              );
            // Most homes watch nobody.
            if (kind === "players" && !totals.players && !lists.players.error) return null;
            return (
              // Until it is known how many there are, the place is there.
              <Few key={kind} name={KINDS[kind].name} total={totals[kind] ?? 1} onAll={onAll}>
                <KindList kind={kind} isShort {...list} />
              </Few>
            );
          })}
      </ListBox>
    </>
  );
}

type ListHeadProps = {
  total: number | undefined;
  /** What it counts, such as `pack`. */
  name: string;
  orders: Order[];
  order: string | undefined;
  onOrder: (order: string) => void;
};

/** How many there are, and the order at the right, which never changes that. */
function ListHead({ total, name, orders, order, onOrder }: ListHeadProps) {
  return (
    <div className="sticky top-0 z-20 flex h-9 items-center justify-between gap-3 border-b bg-secondary px-3 text-secondary-foreground">
      <output className="shrink-0 font-display text-base tabular-nums">
        {total !== undefined && counted(total, name)}
      </output>
      {orders.length > 1 && (
        <Select
          aria-label="Order"
          className="h-7 w-auto"
          value={order}
          onChange={({ target }) => onOrder(target.value)}
        >
          {orders.map((each) => (
            <option key={each.value} value={each.value}>
              {each.name}
            </option>
          ))}
        </Select>
      )}
    </div>
  );
}

/** The songs of a pack are read when somebody opens it, so a list of the songs of an event can lack many. */
function SongsKnown({ search }: { search: DiscoverSearch }) {
  const filter = filterOf("packs", search);
  const [all, known] = useCounts("packs", [filter, `${filter} && songs_known`]);
  if (typeof all !== "number" || typeof known !== "number" || known >= all) return null;
  return (
    <p className="text-muted-foreground">
      Songs known for {known.toLocaleString("en")} of {counted(all, "pack")}. Open a pack to see its songs.{" "}
      <PacksLink search={search}>Show these packs</PacksLink>
    </p>
  );
}
