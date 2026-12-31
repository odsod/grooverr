import { counted } from "@/components/counted";
import { Fold } from "@/components/fold";
import { PackHeadings } from "@/components/pack-row";
import { ListBox } from "@/components/page";
import { LIBRARY_NUMBERS, usePackFacts } from "@/discover/pack-facts";
import { usePublicationsOfLibrary } from "@/discover/use-catalogue";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { LibraryPack } from "@/library/pack-row";
import type { LibrarySearch } from "@/library/search";
import type { PackGroup } from "@/library/use-library";
import { usePlayStyle } from "@/songs/play-style";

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
      <div className="@container">
        <PackHeadings numbers={LIBRARY_NUMBERS} />
        {groups.map(({ path, name, packs }) => (
          <Fold
            key={path}
            name={name}
            note={counted(packs.length, "pack")}
            isOpen={!closed.includes(path)}
            onToggle={onToggle && (() => onToggle(path))}
          >
            <LibraryPacks
              packs={packs}
              open={open}
              onToggle={(pack) => onChange({ pack: pack === open.pack ? undefined : pack, chart: undefined })}
              onChart={(chart) => onChange({ chart })}
            />
          </Fold>
        ))}
      </div>
    </ListBox>
  );
}

type LibraryPacksProps = {
  packs: Pack[];
  open: Pick<LibrarySearch, "pack" | "chart">;
  onToggle: (pack: string) => void;
  onChart: (chart: string) => void;
};

/** The rows are there at once, and what the sites know comes when it is read. */
export function LibraryPacks({ packs, open, onToggle, onChart }: LibraryPacksProps) {
  const publications = usePublicationsOfLibrary();
  const { ofPack } = usePackFacts();
  const { stepsType } = usePlayStyle();
  return packs.map((pack) => {
    const publication = publications?.get(pack.path);
    return (
      <LibraryPack
        key={pack.path}
        pack={pack}
        facts={ofPack(pack, publication, stepsType)}
        publication={publication}
        isOpen={pack.path === open.pack}
        onToggle={() => onToggle(pack.path)}
        chart={open.chart}
        onChart={onChart}
      />
    );
  });
}
