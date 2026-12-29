import { ArrowUpDownIcon, PauseIcon, PlayIcon, XIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";

type PreviewBarProps = {
  title: string;
  artist: string;
  isPlaying: boolean;
  onToggle: () => void;
  arrows: boolean;
  onArrows: () => void;
  onClose: () => void;
  /** Why something is missing. */
  note?: string | undefined;
  /** What takes so long. */
  wait?: string | undefined;
  /** The graph of the steps. */
  children: ReactNode;
};

/** What plays now, below all pages. */
export function PreviewBar(props: PreviewBarProps) {
  const { title, artist, isPlaying, onToggle, arrows, onArrows, onClose, note, wait, children } = props;
  return (
    <section
      aria-label="Preview"
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-t border-primary bg-card px-3 py-2 text-card-foreground"
    >
      <Button size="icon" aria-label={isPlaying ? "Pause" : "Play"} onClick={onToggle}>
        {isPlaying ? <PauseIcon /> : <PlayIcon />}
      </Button>
      <div className="min-w-0 flex-1 md:w-60 md:flex-none">
        <p className="truncate font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">{artist}</p>
      </div>
      <div className="order-last flex w-full min-w-0 flex-col md:order-none md:w-auto md:flex-1">
        {children}
        {wait !== undefined && <output className="animate-pulse text-muted-foreground">{wait}</output>}
        {note !== undefined && <output className="text-xs text-destructive">{note}</output>}
      </div>
      <Button variant="ghost" aria-pressed={arrows} onClick={onArrows} className="aria-pressed:text-primary">
        <ArrowUpDownIcon />
        Arrows
      </Button>
      <Button variant="ghost" size="icon" aria-label="Close the preview" onClick={onClose}>
        <XIcon />
      </Button>
    </section>
  );
}
