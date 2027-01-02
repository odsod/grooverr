import { EllipsisIcon } from "lucide-react";
import { useState } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { type InLibrary, useDelete, useListed } from "@/library/use-delete";
import { useIsAdmin } from "@/playlists/use-can-change";

type DeleteMenuProps = {
  of: InLibrary;
  /** Closes what shows it. */
  onDeleted: () => void;
};

/** What concerns a whole pack or song of the library. Only an Admin can delete one, so others do not see it (ADR-0033). */
export function DeleteMenu({ of, onDeleted }: DeleteMenuProps) {
  const [isAsking, setIsAsking] = useState(false);
  const { displayName } = "pack" in of ? of.pack : of.song;
  if (!useIsAdmin()) return null;
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon" aria-label={`Menu of ${displayName}`} className="text-muted-foreground">
            <EllipsisIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setIsAsking(true)}>Delete…</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Dialog open={isAsking} onOpenChange={setIsAsking}>
        <DialogContent title={`Delete ${displayName}?`}>
          <Question of={of} onClose={() => setIsAsking(false)} onDeleted={onDeleted} />
        </DialogContent>
      </Dialog>
    </>
  );
}

/** Deleted files cannot come back, so this asks first (ADR-0033). */
function Question({ of, onClose, onDeleted }: DeleteMenuProps & { onClose: () => void }) {
  const remove = useDelete(onDeleted);
  return (
    <>
      <p>{"pack" in of ? packText(of.pack) : songText(of.song)}</p>
      <Uses of={of} />
      {remove.error && <ErrorNotice error={remove.error} />}
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="outline" onClick={onClose}>
          Keep it
        </Button>
        <Button disabled={remove.isPending} onClick={() => remove.mutate(of)}>
          {"pack" in of ? "Delete the pack" : "Delete the song"}
        </Button>
      </div>
    </>
  );
}

function packText({ songCount }: Pack): string {
  return `The pack with ${counted(songCount, "song")} and all files in its folder go away, also in the game, and cannot come back. The scores stay.`;
}

function songText({ copySongs }: Song): string {
  const copies = copySongs.length > 0 ? " Its copies in other packs stay." : "";
  return `The files of the song go away, also in the game, and cannot come back. The scores stay.${copies}`;
}

/** Which lists lose something. */
function Uses({ of }: { of: InLibrary }) {
  const { data: listed, error } = useListed(of);
  if (error) return <ErrorNotice error={error} />;
  if (!listed || listed.length === 0) return null;
  const who = "song" in of ? "It is" : listed.length === 1 ? "1 of the songs is" : `${listed.length} of the songs are`;
  return <p>{who} on a playlist or in a course.</p>;
}
