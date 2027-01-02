import { describeError } from "@/api/errors";
import { counted } from "@/components/counted";
import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { useSyncChanges } from "@/sync/use-sync";

type FixResultProps = Pick<ReturnType<typeof useSyncChanges>, "fix">;

/** What came of the last fix, and what is still to do. */
export function FixResult({ fix }: FixResultProps) {
  const done = fix.variables;
  if (!fix.data || !done) return null;
  const songs = counted(done.songs.length, "song");
  if (fix.data.packError !== undefined)
    return (
      <Notice
        tone="error"
        title="The songs are fixed, but the pack is not"
        action={
          <Button variant="outline" disabled={fix.isPending} onClick={() => fix.mutate(done)}>
            Try again
          </Button>
        }
      >
        {describeError(fix.data.packError).detail} Until the pack is fixed too, ITGmania plays {songs} 9 ms late.
      </Notice>
    );
  return (
    <output className="rounded-lg border bg-card px-4 py-2 wrap-anywhere">
      {done.songs.length > 0
        ? `Fixed the sync of ${songs}. In the game, choose “Reload Songs/Courses”.`
        : "Fixed the pack for ITGmania. The game knows it after its next start."}
    </output>
  );
}
