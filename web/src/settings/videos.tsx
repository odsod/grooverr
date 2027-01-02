import { useState } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { sizeText } from "@/discover/format";
import type { Library } from "@/gen/api/grooverr/v1/library_pb";
import { ChoiceRow } from "@/settings/choice-row";
import { usePurgeVideos } from "@/settings/use-library-state";

type VideosProps = {
  library: Library;
  /** If new downloads keep their videos. Not set for a person who cannot change it. */
  onKeep: ((isOn: boolean) => void) | undefined;
};

/** What happens with the videos behind songs (ADR-0056). It is about files, and never about what a game shows. */
export function Videos({ library, onKeep }: VideosProps) {
  const [isAsked, setAsked] = useState(false);
  const { videosKept, deletableVideoCount: count, deletableVideoBytes: bytes } = library;
  return (
    <>
      <ChoiceRow
        title="Keep videos of new downloads"
        text={
          videosKept
            ? "Some songs have a video behind the arrows. Turn this off to save space."
            : "New downloads come without the videos behind the arrows. The game shows the picture of the song."
        }
        isOn={videosKept}
        onChange={onKeep}
      />
      {count > 0 && (
        <div className="flex items-center gap-3">
          <p className="min-w-0 flex-1 tabular-nums">
            {counted(count, "video")} {count === 1 ? "is" : "are"} on the disk. {count === 1 ? "It takes" : "They take"}{" "}
            {sizeText(bytes)}.
          </p>
          {onKeep && (
            <Button variant="outline" onClick={() => setAsked(true)}>
              Delete videos…
            </Button>
          )}
        </div>
      )}
      <p className="text-xs text-muted-foreground">
        This is about space on the disk. To only hide videos while you play, use the option of the game, such as Video
        Backgrounds in DeadSync.
      </p>
      {isAsked && (
        <Dialog open onOpenChange={() => setAsked(false)}>
          <DialogContent title={`Delete ${counted(count, "video")}?`}>
            <Question library={library} onClose={() => setAsked(false)} />
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}

/** Deleted files cannot come back, so this asks first (ADR-0033). */
function Question({ library, onClose }: { library: Library; onClose: () => void }) {
  const purge = usePurgeVideos(onClose);
  return (
    <>
      <p>
        The video files are deleted from the disk, for everybody and also in the game. This frees{" "}
        {sizeText(library.deletableVideoBytes)}. The songs stay, and show their picture.
      </p>
      <p>
        They cannot come back, unless you delete a pack and download it again. Some packs are no longer on any site.
      </p>
      <p className="text-muted-foreground">Banners stay, and so do videos that a song needs.</p>
      {library.videosKept && <p className="text-muted-foreground">New downloads still keep their videos.</p>}
      {purge.error && <ErrorNotice error={purge.error} />}
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="outline" onClick={onClose}>
          Keep them
        </Button>
        <Button disabled={purge.isPending} onClick={() => purge.mutate()}>
          Delete the videos
        </Button>
      </div>
    </>
  );
}
