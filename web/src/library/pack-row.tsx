import { Link } from "@tanstack/react-router";
import type { Row } from "@tanstack/react-table";
import { CompassIcon } from "lucide-react";

import { change } from "@/api/message";
import { HeartButton } from "@/components/heart-button";
import { ErrorNotice } from "@/components/notice";
import { type PackLine, PackRow } from "@/components/pack-row";
import type { Features } from "@/components/table/features";
import type { TableLayout } from "@/components/table/use-columns";
import { Button } from "@/components/ui/button";
import { GetButton } from "@/discover/get-button";
import { Fact, PublicationFacts } from "@/discover/publication-facts";
import { useGet } from "@/discover/use-downloads";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { type Publication, PublicationSchema } from "@/gen/api/grooverr/v1/publication_pb";
import { LibraryMenu } from "@/library/library-menu";
import { PackRelease } from "@/library/pack-release";
import { songsOfStyle, usePackSongs } from "@/library/use-library";
import { useCanGet } from "@/playlists/use-can-change";
import { SelectSongs } from "@/selection/select-songs";
import { useSongFolderName } from "@/settings/use-song-folders";
import { CLOSED, type Opened, type OpenSearch } from "@/songs/open-search";
import { usePlayStyle } from "@/songs/play-style";
import { useSongList } from "@/songs/use-song-list";
import { PackSync } from "@/sync/pack-sync";
import { usePack } from "@/sync/use-sync";

type LibraryPackProps = {
  pack: Pack;
  row: Row<Features, PackLine>;
  layout: TableLayout;
  /** What the sites know about it. Not set if none has it, or until it is read. */
  publication: Publication | undefined;
  heart: boolean;
  /** Not set for a user who can set none, or until the hearts are read. */
  onHeart: ((on: boolean) => void) | undefined;
  isOpen: boolean;
  onToggle: () => void;
  opened: OpenSearch;
  onOpen: (next: Opened & { pack?: undefined }) => void;
};

/** A pack of the library, and its songs if it is open. */
export function LibraryPack(props: LibraryPackProps) {
  const { pack, row, layout, publication, heart, onHeart, isOpen, onToggle, opened, onOpen } = props;
  const get = useGet();
  const canGet = useCanGet();
  return (
    <PackRow
      row={row}
      layout={layout}
      isOpen={isOpen}
      onToggle={onToggle}
      action={
        <>
          <HeartButton on={heart} name={pack.displayName} onChange={onHeart} />
          {publication &&
            (pack.incomplete && canGet ? (
              <GetButton publication={publication} isIncomplete onGet={(wanted) => get.mutate(wanted)} />
            ) : (
              <Button asChild variant="ghost" size="icon" className="text-muted-foreground">
                <Link
                  to="/discover"
                  search={{ q: publication.displayName, show: "packs", pack: publication.path }}
                  aria-label={`${pack.displayName} in Discover`}
                  title="In Discover"
                >
                  <CompassIcon />
                </Link>
              </Button>
            ))}
        </>
      }
    >
      {get.error && <ErrorNotice error={get.error} />}
      <PackHead
        pack={pack}
        publication={publication && change(PublicationSchema, publication, { levels: row.original.facts.levels })}
        onDeleted={() => onOpen({ pack: undefined, ...CLOSED })}
      />
      <PackSongs pack={pack} opened={opened} onOpen={onOpen} />
    </PackRow>
  );
}

function PackSongs({ pack, opened, onOpen }: Pick<LibraryPackProps, "pack" | "opened" | "onOpen">) {
  const { data: songs, error, refetch } = usePackSongs(pack.path);
  const { stepsType } = usePlayStyle();
  useSongList(songs ?? [], opened, onOpen);
  if (error)
    return (
      <ErrorNotice
        error={error}
        action={
          <Button variant="outline" onClick={() => void refetch()}>
            Try again
          </Button>
        }
      />
    );
  // As high as the songs will be, so that nothing jumps when they come.
  if (!songs)
    return <div className="animate-pulse bg-muted" style={{ height: `${songsOfStyle(pack, stepsType) * 3}rem` }} />;
  return <SelectSongs name={`Songs of ${pack.displayName}`} songs={songs} open={opened} onOpen={onOpen} />;
}

type PackHeadProps = Pick<LibraryPackProps, "pack" | "publication"> & { onDeleted: () => void };

/** What an open pack says above its songs. */
function PackHead({ pack: listed, publication, onDeleted }: PackHeadProps) {
  // The library can be some minutes old.
  const pack = usePack(listed.path) ?? listed;
  const songFolder = useSongFolderName()(pack.songFolder);
  return (
    <div className="flex items-start gap-2 border-b p-3">
      <div className="grid min-w-0 flex-1 gap-3">
        {publication && (
          <PublicationFacts publication={publication}>
            <Fact name="Source">
              <PackRelease publication={publication} />
            </Fact>
          </PublicationFacts>
        )}
        {songFolder !== undefined && <p className="text-muted-foreground">In the song folder {songFolder}</p>}
        <PackSync path={pack.path} />
      </div>
      {pack.corrected && (
        <span className="leading-9 text-muted-foreground" title="Grooverr changed it, and has the originals">
          Corrected
        </span>
      )}
      <LibraryMenu of={{ pack }} onDeleted={onDeleted} />
    </div>
  );
}
