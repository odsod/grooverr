import { ListPlusIcon, XIcon } from "lucide-react";
import { use, useState } from "react";
import { createPortal } from "react-dom";

import { counted } from "@/components/counted";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { PutOnPlaylist } from "@/playlists/add-many";
import { BarPlace } from "@/selection/bar-place";
import type { Line } from "@/selection/lines";

type SelectionBarProps = {
  /** What is selected. */
  lines: Line[];
  what: "song" | "chart";
  onEnd: () => void;
};

/** What a person can do with all that is selected. */
export function SelectionBar({ lines, what, onEnd }: SelectionBarProps) {
  const place = use(BarPlace);
  const [dialog, setDialog] = useState<"playlist">();
  const close = () => setDialog(undefined);
  const songs = [...new Set(lines.map(({ song }) => song))];
  const isNone = lines.length === 0;
  const [count, noun] = counted(lines.length, what).split(" ");
  if (!place) return null;
  return createPortal(
    <section aria-label="Selected" className="flex items-center gap-2 rounded-lg border border-ring bg-card p-2 pl-4">
      <output className="min-w-0 flex-1 truncate font-display tabular-nums">
        {/* A phone has no room for the word. */}
        {count} <span className="max-sm:sr-only">{noun}</span>
      </output>
      <Button variant="outline" disabled={isNone} className="max-sm:px-2.5" onClick={() => setDialog("playlist")}>
        <ListPlusIcon />
        Playlist
      </Button>
      <Button variant="ghost" size="icon" aria-label="Stop selecting" title="Stop selecting" onClick={onEnd}>
        <XIcon />
      </Button>
      <Dialog open={dialog === "playlist"} onOpenChange={close}>
        <PutOnPlaylist songs={songs} />
      </Dialog>
    </section>,
    place,
  );
}
