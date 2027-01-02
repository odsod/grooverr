import { isFieldSet } from "@bufbuild/protobuf";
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
import { sizeText } from "@/discover/format";
import { type Pack, PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { EditPack } from "@/library/edit-pack";
import { type InLibrary, useDelete, useListed } from "@/library/use-delete";
import { useIsAdmin, useIsEditor, useIsWritable } from "@/playlists/use-can-change";
import { RestoreDialog } from "@/sync/restore-dialog";
import { usePack, useSyncChanges } from "@/sync/use-sync";

type LibraryMenuProps = {
  of: InLibrary;
  /** Closes what shows it. */
  onDeleted: () => void;
};

/** What concerns a whole pack or song of the library. A person sees only what they can do (ADR-0033). */
export function LibraryMenu({ of, onDeleted }: LibraryMenuProps) {
  const [dialog, setDialog] = useState<"edit" | "restore" | "delete">();
  const { restore } = useSyncChanges();
  const packOfSong = usePack("song" in of ? of.song.pack : "");
  const isWritable = useIsWritable()("pack" in of ? of.pack : packOfSong);
  const canDelete = useIsAdmin() && isWritable;
  const canEdit = useIsEditor() && isWritable && "pack" in of;
  const { displayName } = "pack" in of ? of.pack : of.song;
  const close = () => setDialog(undefined);
  if (!canEdit && !canDelete) return null;
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon" aria-label={`Menu of ${displayName}`} className="text-muted-foreground">
            <EllipsisIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {canEdit && <DropdownMenuItem onSelect={() => setDialog("edit")}>Edit…</DropdownMenuItem>}
          {canEdit && of.pack.corrected && (
            <DropdownMenuItem onSelect={() => setDialog("restore")}>Restore originals…</DropdownMenuItem>
          )}
          {canDelete && <DropdownMenuItem onSelect={() => setDialog("delete")}>Delete…</DropdownMenuItem>}
        </DropdownMenuContent>
      </DropdownMenu>
      {dialog === "edit" && canEdit && (
        <Dialog open onOpenChange={close}>
          <DialogContent title={`Edit ${displayName}`}>
            <EditPack pack={of.pack} onClose={close} />
          </DialogContent>
        </Dialog>
      )}
      {dialog === "restore" && <RestoreDialog of={of} restore={restore} onClose={close} />}
      {dialog === "delete" && (
        <Dialog open onOpenChange={close}>
          <DialogContent title={`Delete ${displayName}?`}>
            <Question of={of} onClose={close} onDeleted={onDeleted} />
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}

/** Deleted files cannot come back, so this asks first (ADR-0033). */
function Question({ of, onClose, onDeleted }: LibraryMenuProps & { onClose: () => void }) {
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

function packText(pack: Pack): string {
  const { songCount, sizeBytes } = pack;
  const freed = isFieldSet(pack, PackSchema.field.sizeBytes) ? ` This frees ${sizeText(sizeBytes)}.` : "";
  return `The pack with ${counted(songCount, "song")} and all files in its folder go away, also in the game, and cannot come back. The scores stay.${freed}`;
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
