import { PackHeadings, type PackNumber, PackRow } from "@/components/pack-row";
import { GetButton } from "@/discover/get-button";
import { useIncompletePacks, usePackFacts } from "@/discover/pack-facts";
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
  numbers: PackNumber[];
  opened: Opened;
};

/** Packs of all sites that open to their songs, as in the library. */
export function PublicationList({ publications, levels, numbers, opened }: PublicationListProps) {
  const { ofPublication } = usePackFacts();
  const incomplete = useIncompletePacks();
  return (
    <div className="@container">
      <PackHeadings numbers={numbers} />
      <ul aria-label="Packs">
        {publications.map((publication) => {
          const { path, pack } = publication;
          const own = incomplete.find((each) => each.path === pack);
          const isOpen = path === opened.pack;
          return (
            <PackRow
              key={path}
              facts={ofPublication(publication, own)}
              levels={levels}
              numbers={numbers}
              isOpen={isOpen}
              onToggle={() => opened.onPack(isOpen ? undefined : path)}
              action={<GetButton publication={publication} isIncomplete={own !== undefined} onGet={opened.onGet} />}
            >
              <PublicationDetails publication={publication} opened={opened} />
            </PackRow>
          );
        })}
      </ul>
    </div>
  );
}
