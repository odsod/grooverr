import { Select } from "@/components/select";
import { siteOf } from "@/discover/format";
import { rankingName } from "@/discover/search";
import { useSiteNames } from "@/discover/use-catalogue";
import type { Ranking } from "@/gen/api/grooverr/v1/ranking_pb";

type OrderChoiceProps = {
  rankings: Ranking[];
  /** The orders beside those of the rankings. */
  others?: { value: string; name: string }[];
  value: string;
  onChange: (order: string) => void;
};

/** Which list of which site gives the order. */
export function OrderChoice({ rankings, others = [], value, onChange }: OrderChoiceProps) {
  const nameOf = useSiteNames();
  return (
    <Select
      aria-label="Order"
      title={rankings.find(({ path }) => path === value)?.description}
      className="h-8 w-auto max-w-64 shrink-0"
      value={value}
      onChange={({ target }) => onChange(target.value)}
    >
      {rankings.map((ranking) => (
        <option key={ranking.path} value={ranking.path}>
          {rankingName(ranking, nameOf(siteOf(ranking.path)))}
        </option>
      ))}
      {others.map((other) => (
        <option key={other.value} value={other.value}>
          {other.name}
        </option>
      ))}
    </Select>
  );
}
