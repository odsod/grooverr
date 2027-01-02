import { ArrowUpDownIcon, DrumIcon, PauseIcon, PlayIcon, SkipBackIcon, SkipForwardIcon, XIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";

type PreviewBarProps = {
  title: string;
  artist: string;
  isPlaying: boolean;
  onToggle: () => void;
  /** To the other songs of the list that it came from. Each is not set if there is no other. Not set without a list. */
  moves?: { onNext: (() => void) | undefined; onPrevious: (() => void) | undefined } | undefined;
  arrows: boolean;
  onArrows: () => void;
  /** If each step has a sound. */
  claps: boolean;
  onClaps: () => void;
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
  const { title, artist, isPlaying, onToggle, moves, arrows, onArrows, onClose, note, wait, children } = props;
  const { claps, onClaps } = props;
  return (
    <section
      aria-label="Preview"
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-t border-primary bg-card px-3 py-2 text-card-foreground"
    >
      <div className="flex gap-1">
        {moves && (
          <MoveButton name={moves.onPrevious ? "Previous song" : "No previous song"} onMove={moves.onPrevious}>
            <SkipBackIcon />
          </MoveButton>
        )}
        <Button size="icon" aria-label={isPlaying ? "Pause" : "Play"} onClick={onToggle}>
          {isPlaying ? <PauseIcon /> : <PlayIcon />}
        </Button>
        {moves && (
          <MoveButton name={moves.onNext ? "Next song" : "No next song"} onMove={moves.onNext}>
            <SkipForwardIcon />
          </MoveButton>
        )}
      </div>
      <div className="min-w-0 flex-1 md:w-60 md:flex-none">
        <p className="truncate font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">{artist}</p>
      </div>
      <div className="order-last flex w-full min-w-0 flex-col md:order-none md:w-auto md:flex-1">
        {children}
        {wait !== undefined && <output className="animate-pulse text-muted-foreground">{wait}</output>}
        {note !== undefined && <output className="text-xs text-destructive">{note}</output>}
      </div>
      <Button
        variant="ghost"
        aria-pressed={claps}
        title="A sound on each step, to hear if the steps fit the music"
        onClick={onClaps}
        className="aria-pressed:text-primary"
      >
        <DrumIcon />
        <span className="max-md:sr-only">Claps</span>
      </Button>
      <Button variant="ghost" aria-pressed={arrows} onClick={onArrows} className="aria-pressed:text-primary">
        <ArrowUpDownIcon />
        <span className="max-md:sr-only">Arrows</span>
      </Button>
      <Button variant="ghost" size="icon" aria-label="Close the preview" onClick={onClose}>
        <XIcon />
      </Button>
    </section>
  );
}

type MoveButtonProps = { name: string; onMove: (() => void) | undefined; children: ReactNode };

function MoveButton({ name, onMove, children }: MoveButtonProps) {
  return (
    <Button variant="ghost" size="icon" aria-label={name} title={name} disabled={!onMove} onClick={onMove}>
      {children}
    </Button>
  );
}
