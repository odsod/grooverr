import { Button } from "@/components/ui/button";
import {
  type DiscoverSearch,
  filterOf,
  type Kind,
  type Label,
  labelsOf,
  listOf,
  NO_FILTERS,
  NO_LIST,
} from "@/discover/search";
import { useCounts, useNames } from "@/discover/use-catalogue";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";

type NothingProps = {
  kind: Kind;
  search: DiscoverSearch;
  rankings: Ranking[];
  onChange: (change: DiscoverSearch) => void;
};

const NONE: Record<Kind, string> = {
  events: "Grooverr has not read the list of events yet, or could not.",
  artists: "No site names a step artist yet.",
  packs: "No site has given a list of packs yet.",
  songs: "No songs are known yet. Open a pack to see its songs.",
};

/** Why a list is empty: the filter without which there would be some, and a button that takes it away. */
export function Nothing({ kind, search, rankings, onChange }: NothingProps) {
  const ranking = listOf(search, kind, rankings);
  const names = useNames();
  const labels = labelsOf(search, ranking, names);
  if (search.q !== undefined) labels.unshift({ text: search.q, without: { q: undefined } });
  if (labels.length === 0) return NONE[kind];
  if (kind === "packs" || kind === "songs")
    return <Causes kind={kind} search={search} ranking={ranking} labels={labels} onChange={onChange} />;
  // Only the words and the years can leave out one of these.
  return <Removals labels={labels} onChange={onChange} />;
}

type CausesProps = Pick<NothingProps, "search" | "onChange"> & {
  kind: "packs" | "songs";
  ranking: Ranking | undefined;
  labels: Label[];
};

function Causes({ kind, search, ranking, labels, onChange }: CausesProps) {
  const counts = useCounts(
    kind,
    labels.map(({ without }) =>
      filterOf(kind, { ...search, ...without }, without.list === NO_LIST ? undefined : ranking),
    ),
  );
  if (counts.includes(undefined)) return <span className="animate-pulse">Nothing fits. Looking for the reason…</span>;
  const causes = labels.filter((_, index) => (counts[index] ?? 0) > 0);
  if (causes.length > 0) return <Removals labels={causes} onChange={onChange} />;
  return (
    <div className="grid justify-items-start gap-2">
      <p>Nothing fits {labels.map(({ text }) => `“${text}”`).join(" and ")}.</p>
      <Button variant="outline" onClick={() => onChange(NO_FILTERS)}>
        Take all away
      </Button>
    </div>
  );
}

function Removals({ labels, onChange }: { labels: Label[]; onChange: (change: DiscoverSearch) => void }) {
  return (
    <ul className="grid gap-2">
      {labels.map(({ text, without }) => (
        <li key={text} className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <span className="wrap-anywhere">
            {"missing" in without ? "The library has all that is in this list." : `“${text}” leaves nothing here.`}
          </span>
          <Button variant="outline" className="h-8 max-w-full px-3" onClick={() => onChange(without)}>
            <span className="truncate">Take “{text}” away</span>
          </Button>
        </li>
      ))}
    </ul>
  );
}
