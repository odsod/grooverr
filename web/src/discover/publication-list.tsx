import { PackRow, usePackTable } from "@/components/pack-row";
import { Table, TableHeading } from "@/components/table/table";
import { GetButton } from "@/discover/get-button";
import { ONLY_IN_LIBRARY, useIncompletePacks, usePackFacts } from "@/discover/pack-facts";
import { PublicationDetails } from "@/discover/publication-details";
import type { Wanted } from "@/discover/use-downloads";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import type { LevelRange } from "@/songs/levels";

/** What is open, and how to open or get something else. */
export type Opened = {
  pack: string | undefined;
  onPack: (pack: string | undefined) => void;
  song: string | undefined;
  onSong: (song: string | undefined) => void;
  onGet: (wanted: Wanted) => void;
};

type PublicationListProps = {
  publications: Publication[];
  /** The levels that a person looks for. */
  levels: LevelRange;
  /** The IDs of the columns whose site is off. */
  missing: string[];
  orderBy: string | undefined;
  opened: Opened;
};

/** Packs of all sites that open to their songs, as in the library. */
export function PublicationList({ publications, levels, missing, orderBy, opened }: PublicationListProps) {
  const { ofPublication } = usePackFacts();
  const incomplete = useIncompletePacks();
  const ownOf = ({ pack }: Publication) => incomplete.find(({ path }) => path === pack);
  const lines = publications.map((publication) => ({
    path: publication.path,
    facts: ofPublication(publication, ownOf(publication)),
    levels,
  }));
  const { table, layout, menu, measure } = usePackTable({ lines, missing: [...ONLY_IN_LIBRARY, ...missing], orderBy });
  return (
    <Table ref={measure} aria-label="Packs">
      <TableHeading table={table} layout={layout} menu={menu} expands />
      {publications.map((publication) => {
        const { path } = publication;
        const isOpen = path === opened.pack;
        return (
          <PackRow
            key={path}
            row={table.getRow(path)}
            layout={layout}
            isOpen={isOpen}
            onToggle={() => opened.onPack(isOpen ? undefined : path)}
            action={
              <GetButton
                publication={publication}
                isIncomplete={ownOf(publication) !== undefined}
                onGet={opened.onGet}
              />
            }
          >
            <PublicationDetails publication={publication} opened={opened} />
          </PackRow>
        );
      })}
    </Table>
  );
}
