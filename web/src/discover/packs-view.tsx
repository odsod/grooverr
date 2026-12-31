import { ChoiceFilter, Filters, LevelFilter, ToggleFilter } from "@/components/filters";
import { ListBox } from "@/components/page";
import { OrderChoice } from "@/discover/order-choice";
import { type Opened, PublicationList } from "@/discover/publication-list";
import { type DiscoverSearch, NO_FILTERS, ORDERS, packFilter } from "@/discover/search";
import { useCatalogue } from "@/discover/use-catalogue";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";

/** The words that most packs have. The API has no list of all of them. */
const TAGS = [
  "all-around",
  "compilation",
  "double",
  "fun",
  "mods",
  "single",
  "speed",
  "stream",
  "technical",
  "tournament",
];

type PacksViewProps = Opened & {
  search: DiscoverSearch;
  /** Those of packs. */
  rankings: Ranking[];
  /** The path of a ranking, or one of `ORDERS`. */
  order: string;
  onChange: (change: DiscoverSearch) => void;
};

/** The packs of all sites, first without those that the library has. */
export function PacksView({ search, rankings, order, onChange, ...opened }: PacksViewProps) {
  const { min, max, tag, all } = search;
  const { isEmpty } = useCatalogue();
  // The address can have another one.
  const tags = tag === undefined || TAGS.includes(tag) ? TAGS : [...TAGS, tag].toSorted();
  const own = Object.entries(ORDERS).find(([key]) => key === order)?.[1];
  const ranking = own ? undefined : order;
  const filter = packFilter(search, ranking);
  const isFiltered = [min, max, tag].some((value) => value !== undefined);
  const leftOut = [(min ?? max) !== undefined && "levels", tag !== undefined && "tags"].filter(Boolean);
  return (
    <>
      <Filters onClear={isFiltered || all ? () => onChange(NO_FILTERS) : undefined}>
        <OrderChoice
          rankings={rankings}
          others={Object.entries(ORDERS).map(([value, { name }]) => ({ value, name }))}
          value={order}
          onChange={(next) => onChange({ order: next })}
        />
        <LevelFilter min={min} max={max} onChange={onChange} />
        <ChoiceFilter
          name="Tag"
          options={tags.map((value) => ({ value, name: value }))}
          value={tag}
          onChange={(next) => onChange({ tag: next })}
        />
        <ToggleFilter
          name="Also what I have"
          isOn={all === true}
          onChange={(isOn) => onChange({ all: isOn || undefined })}
        />
      </Filters>
      {leftOut.length > 0 && (
        <p className="text-muted-foreground">Packs whose {leftOut.join(" or ")} no site knows are left out.</p>
      )}
      {/* Another list starts at its top. */}
      <ListBox key={`${filter} ${order}`}>
        <PublicationList
          filter={filter}
          {...(own && { orderBy: own.orderBy })}
          ranking={ranking}
          levels={{ min, max }}
          empty={
            isEmpty
              ? "No site has given a list of packs yet."
              : isFiltered
                ? "No pack fits. Take a filter away to see more."
                : "The library has all that is in this list."
          }
          {...opened}
        />
      </ListBox>
    </>
  );
}
