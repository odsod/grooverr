import { useState } from "react";

import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { useIsEditor, useIsWritable } from "@/playlists/use-can-change";
import { FixDialog } from "@/sync/fix-dialog";
import { FixResult } from "@/sync/fix-result";
import { packSyncText } from "@/sync/sync-words";
import { usePack, useSongsOfPack, useSyncChanges } from "@/sync/use-sync";

/** If the songs of a pack are in time with their music, and what a person can do about it. */
export function PackSync({ path }: { path: string }) {
  const pack = usePack(path);
  const { data: songs, error } = useSongsOfPack(path);
  const isWritable = useIsWritable();
  const canChange = useIsEditor() && isWritable(pack);
  const changes = useSyncChanges();
  const [isFixing, setIsFixing] = useState(false);
  if (error) return <ErrorNotice error={error} />;
  return (
    <section aria-label="Sync" className="grid gap-2">
      <FixResult {...changes} />
      {/* As high as with a button, so that the songs below do not jump. */}
      <div className="flex min-h-7 flex-wrap items-center gap-x-4 gap-y-1">
        <h3 className="text-muted-foreground">Sync</h3>
        {pack && songs && (
          <PackLine pack={pack} songs={songs} onFix={canChange ? () => setIsFixing(true) : undefined} />
        )}
      </div>
      {isFixing && pack && songs && (
        <FixDialog pack={pack} songs={songs} fix={changes.fix} onClose={() => setIsFixing(false)} />
      )}
    </section>
  );
}

type PackLineProps = {
  pack: Pack;
  songs: Song[];
  /** Not set for a person who cannot change it. */
  onFix: (() => void) | undefined;
};

function PackLine({ pack, songs, onFix }: PackLineProps) {
  const { text, isToFix } = packSyncText(songs, pack.sync);
  return (
    <>
      <output className="tabular-nums">{text}</output>
      {onFix && (
        <Button variant="outline" size="small" onClick={onFix}>
          {isToFix ? "Fix sync…" : "Change…"}
        </Button>
      )}
    </>
  );
}
