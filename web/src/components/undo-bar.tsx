import { Button } from "@/components/ui/button";

type UndoBarProps = {
  /** What was done, such as "Moved Neon Harbor". */
  what: string;
  onUndo: () => void;
  disabled?: boolean;
};

/** Says what was just done, and takes it back (ADR-0033). */
export function UndoBar({ what, onUndo, disabled }: UndoBarProps) {
  return (
    <output className="flex items-center justify-between gap-3 rounded-lg border bg-card py-1.5 pr-2 pl-4">
      <span className="min-w-0 wrap-anywhere">{what}</span>
      <Button variant="outline" disabled={disabled} onClick={onUndo}>
        Undo
      </Button>
    </output>
  );
}
