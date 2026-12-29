import { useAppHotkeyList, useFormatForDisplay } from "@tanstack/react-hotkeys";

import { Dialog, DialogContent } from "@/components/ui/dialog";

type ShortcutListProps = { open: boolean; onOpenChange: (open: boolean) => void };

/** All shortcuts of the page, from `shortcuts.ts`. */
export function ShortcutList({ open, onOpenChange }: ShortcutListProps) {
  const rows = useAppHotkeyList();
  const format = useFormatForDisplay();
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent title="Shortcuts">
        <dl className="grid grid-cols-[1fr_auto] items-center gap-2">
          {rows.map(({ appHotkey }) => (
            <div key={appHotkey.id} className="contents">
              <dt>{appHotkey.meta?.name}</dt>
              <dd>
                <kbd className="rounded-sm border bg-muted px-2 py-0.5 font-display">
                  {appHotkey.hotkey && format(appHotkey.hotkey)}
                </kbd>
              </dd>
            </div>
          ))}
        </dl>
      </DialogContent>
    </Dialog>
  );
}
