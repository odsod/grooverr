import { Fold } from "@/components/fold";
import { ListBox } from "@/components/page";
import { PackRow } from "@/library/pack-row";
import type { LibrarySearch } from "@/library/search";
import type { PackGroup } from "@/library/use-library";

type PackTreeProps = {
  groups: PackGroup[];
  /** The series that are closed. */
  closed?: string[];
  /** Not set if no series can close. */
  onToggle?: (series: string) => void;
  open: LibrarySearch;
  onChange: (change: LibrarySearch) => void;
};

/** From series to pack to song, all in one list. As in the game, only one pack is open. */
export function PackTree({ groups, closed = [], onToggle, open, onChange }: PackTreeProps) {
  return (
    <ListBox>
      {groups.map(({ path, name, packs }) => (
        <Fold
          key={path}
          name={name}
          note={packCount(packs.length)}
          isOpen={!closed.includes(path)}
          onToggle={onToggle && (() => onToggle(path))}
        >
          {packs.map((pack) => (
            <PackRow
              key={pack.path}
              pack={pack}
              isOpen={pack.path === open.pack}
              onToggle={() => onChange({ pack: pack.path === open.pack ? undefined : pack.path, chart: undefined })}
              chart={open.chart}
              onChart={(chart) => onChange({ chart })}
            />
          ))}
        </Fold>
      ))}
    </ListBox>
  );
}

export function packCount(count: number): string {
  return `${count.toLocaleString("en")} ${count === 1 ? "pack" : "packs"}`;
}
