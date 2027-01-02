import { useHearts } from "@/charts/use-hearts";
import { counted } from "@/components/counted";
import { TableFold } from "@/components/fold";
import { ErrorNotice } from "@/components/notice";
import { usePackTable } from "@/components/pack-row";
import { ListBox } from "@/components/page";
import { Table, TableHeading } from "@/components/table/table";
import { MISSING_IN_LIBRARY, usePackFacts } from "@/discover/pack-facts";
import { usePublicationsOfLibrary } from "@/discover/use-catalogue";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { LibraryPack } from "@/library/pack-row";
import type { LibrarySearch } from "@/library/search";
import type { PackGroup } from "@/library/use-library";
import { CLOSED } from "@/songs/open-search";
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
  const { table, layout, menu, measure, error, ofRow } = useLibraryPacks(groups.flatMap(({ packs }) => packs));
  return (
    <>
      {error && <ErrorNotice error={error} />}
      <ListBox>
        <Table ref={measure} aria-label="Packs">
          <TableHeading table={table} layout={layout} menu={menu} expands />
          {groups.map(({ path, name, packs }) => (
            <TableFold
              key={path}
              name={name}
              note={counted(packs.length, "pack")}
              isOpen={!closed.includes(path)}
              onToggle={onToggle && (() => onToggle(path))}
            >
              {packs.map((pack) => (
                <LibraryPack
                  key={pack.path}
                  pack={pack}
                  row={table.getRow(pack.path)}
                  layout={layout}
                  {...ofRow(pack)}
                  isOpen={pack.path === open.pack}
                  onToggle={() => onChange({ pack: pack.path === open.pack ? undefined : pack.path, ...CLOSED })}
                  opened={open}
                  onOpen={onChange}
                />
              ))}
            </TableFold>
          ))}
        </Table>
      </ListBox>
    </>
  );
}

type PackListProps = {
  packs: Pack[];
  onOpen: (pack: string) => void;
};

/** A few packs without their songs, which need more room than there is here. */
export function PackList({ packs, onOpen }: PackListProps) {
  const { table, layout, menu, measure, error, ofRow } = useLibraryPacks(packs);
  return (
    <>
      {error && <ErrorNotice error={error} />}
      <Table ref={measure} aria-label="Packs">
        <TableHeading table={table} layout={layout} menu={menu} expands />
        {packs.map((pack) => (
          <LibraryPack
            key={pack.path}
            pack={pack}
            row={table.getRow(pack.path)}
            layout={layout}
            {...ofRow(pack)}
            isOpen={false}
            onToggle={() => onOpen(pack.path)}
            opened={CLOSED}
            onOpen={() => {}}
          />
        ))}
      </Table>
    </>
  );
}

/** The rows are there at once, and what the sites know comes when it is read. */
function useLibraryPacks(packs: Pack[]) {
  const publications = usePublicationsOfLibrary();
  const { ofPack } = usePackFacts();
  const { stepsType } = usePlayStyle();
  const lines = packs.map((pack) => ({
    path: pack.path,
    facts: ofPack(pack, publications?.get(pack.path), stepsType),
    picture: pack.bannerUrl,
  }));
  const { hearts, error, change } = useHearts();
  const ofRow = ({ path }: Pack) => ({
    publication: publications?.get(path),
    heart: hearts?.has(path) ?? false,
    // Without the hearts of now, nobody knows what a press means.
    onHeart: hearts && ((on: boolean) => change({ path, on })),
  });
  return { error, ofRow, ...usePackTable({ lines, missing: MISSING_IN_LIBRARY }) };
}
