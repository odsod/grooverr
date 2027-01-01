import { cn } from "cn";

/** Further away than this is at the end of the line. */
const MOST_MS = 20;

type SyncRulerProps = {
  /** How long the arrows are before the music, in milliseconds. Below 0 they are after it. */
  early: number;
  tone: "right" | "off" | "unsure";
  /** Says what the two sides are. */
  withWords?: boolean;
};

/** Where the arrows are, beside the music in the middle. The text beside it says the same. */
export function SyncRuler({ early, tone, withWords = false }: SyncRulerProps) {
  const place = 50 - (Math.max(-MOST_MS, Math.min(MOST_MS, early)) / MOST_MS) * 46;
  return (
    <div aria-hidden className="grid min-w-24 gap-0.5">
      <div className="relative h-4">
        <span className="absolute inset-x-0 top-1/2 border-t border-input" />
        <span className="absolute inset-y-0.5 left-1/2 border-l border-muted-foreground" />
        <span
          style={{ left: `${place}%` }}
          className={cn(
            "absolute top-1/2 size-3 -translate-1/2 rounded-full border-2",
            tone === "right" && "border-foreground bg-foreground",
            tone === "off" && "border-primary bg-primary",
            tone === "unsure" && "border-primary bg-card",
          )}
        />
      </div>
      {withWords && (
        <div className="flex justify-between text-xs text-muted-foreground">
          <span>early</span>
          <span>music</span>
          <span>late</span>
        </div>
      )}
    </div>
  );
}
