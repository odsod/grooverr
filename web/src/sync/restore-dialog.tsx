import { reasonOf } from "@/api/errors";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";
import type { Original, useSyncChanges } from "@/sync/use-sync";

type RestoreDialogProps = {
  of: Original;
  restore: ReturnType<typeof useSyncChanges>["restore"];
  onClose: () => void;
};

/** Asks before something goes that only a person has: a sync from the game, or the name that somebody gave a pack. */
export function RestoreDialog({ of, restore, onClose }: RestoreDialogProps) {
  const isChangedInGame = reasonOf(restore.error) === ErrorReason.FILE_CHANGED;
  const close = () => {
    restore.reset();
    onClose();
  };
  return (
    <Dialog open onOpenChange={close}>
      <DialogContent title={"song" in of ? "Restore the original?" : "Restore the originals?"}>
        <p>
          {"song" in of
            ? `${of.song.displayName} gets the sync back that its maker wrote.`
            : `All songs of ${of.pack.displayName} get the sync back that their makers wrote. The pack gets its first name, series, year and banner back too.`}
        </p>
        {isChangedInGame && (
          <p role="alert">
            A player changed the sync in the game. Go back to the original anyway? That change is lost.
          </p>
        )}
        {restore.error && !isChangedInGame && <ErrorNotice error={restore.error} />}
        <div className="flex flex-wrap justify-end gap-2">
          <Button variant="outline" onClick={close}>
            Keep it
          </Button>
          <Button
            disabled={restore.isPending}
            onClick={() => restore.mutate({ of, force: isChangedInGame }, { onSuccess: close })}
          >
            {isChangedInGame ? "Restore anyway" : "Restore"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
