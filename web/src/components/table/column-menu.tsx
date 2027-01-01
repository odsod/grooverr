import { SlidersHorizontalIcon } from "lucide-react";

import { SortableList } from "@/components/sortable-list";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";

export type ColumnLine = {
  id: string;
  name: string;
  isShown: boolean;
  /** The list is sorted by it, so it cannot be hidden. */
  isSorted: boolean;
  /** It is on, but has no room now. */
  isWithoutRoom: boolean;
};

export type ColumnMenuProps = {
  /** All that can be hidden and moved, in their order. */
  columns: ColumnLine[];
  onShow: (id: string, isOn: boolean) => void;
  onMove: (ids: string[]) => void;
  /** Not set if all is as at first. */
  onSetBack: (() => void) | undefined;
};

/** Which columns a table shows, and in which order. */
export function ColumnMenu({ columns, onShow, onMove, onSetBack }: ColumnMenuProps) {
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          aria-label="Columns"
          title="Columns"
          className="size-7 text-muted-foreground"
        >
          <SlidersHorizontalIcon />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" aria-label="Columns">
        <p className="pb-2 text-xs text-muted-foreground">If there is no room for all, the last ones go first.</p>
        <div className="max-h-96 overflow-y-auto">
          <SortableList items={columns} onMove={(items) => onMove(items.map(({ id }) => id))}>
            {({ id, name, isShown, isSorted, isWithoutRoom }) => (
              <label className="flex min-h-10 cursor-pointer items-center gap-2 pr-1">
                <span className="min-w-0 flex-1">
                  {name}
                  {isSorted && <span className="block text-xs text-muted-foreground">Sorts the list</span>}
                  {isWithoutRoom && <span className="block text-xs text-muted-foreground">No room now</span>}
                </span>
                <Switch
                  aria-label={name}
                  checked={isShown}
                  disabled={isSorted}
                  onCheckedChange={(isOn) => onShow(id, isOn)}
                />
              </label>
            )}
          </SortableList>
        </div>
        <Button variant="ghost" className="mt-2 w-full" disabled={!onSetBack} onClick={onSetBack}>
          Set back
        </Button>
      </PopoverContent>
    </Popover>
  );
}
