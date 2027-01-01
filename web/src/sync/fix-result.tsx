import type { UseMutationResult } from "@tanstack/react-query";

import { describeError } from "@/api/errors";
import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { UndoBar } from "@/components/undo-bar";
import type { Fix, useSyncChanges } from "@/sync/use-sync";

type FixResultProps = Pick<ReturnType<typeof useSyncChanges>, "fix" | "undo">;

/** What came of the last fix: an undo, or what is still to do. */
export function FixResult({ fix, undo }: FixResultProps) {
  const takeBack = (done: Fix) => undo.mutate(done, { onSuccess: () => fix.reset() });
  if (undo.error) return <ErrorNotice error={undo.error} action={<Retry of={undo} />} />;
  const done = fix.variables;
  if (!fix.data || !done) return null;
  const songs = counted(done.songs.length, "song");
  if (fix.data.packError !== undefined)
    return (
      <Notice
        tone="error"
        title="The songs are fixed, but the pack is not"
        action={
          <div className="flex gap-2">
            <Button variant="outline" disabled={fix.isPending} onClick={() => fix.mutate(done)}>
              Try again
            </Button>
            <Button variant="ghost" disabled={undo.isPending} onClick={() => takeBack(done)}>
              Undo
            </Button>
          </div>
        }
      >
        {describeError(fix.data.packError).detail} Until the pack is fixed too, ITGmania plays {songs} 9 ms late.
      </Notice>
    );
  const what =
    done.songs.length > 0
      ? `Fixed the sync of ${songs}. In the game, choose “Reload Songs/Courses”.`
      : "Fixed the pack for ITGmania. The game knows it after its next start.";
  return <UndoBar what={what} disabled={undo.isPending} onUndo={() => takeBack(done)} />;
}

function Retry({ of }: { of: UseMutationResult<void, Error, Fix> }) {
  return (
    <Button variant="outline" onClick={() => of.variables && of.mutate(of.variables)}>
      Try again
    </Button>
  );
}
