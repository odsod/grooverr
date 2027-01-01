import type { LucideIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

type SignProps = {
  name: string;
  icon: LucideIcon;
  /** How many are at work. */
  working?: number;
  /** How many this person must correct. */
  wrong?: number;
  /** What a screen reader says for `wrong`, such as "failed". */
  wrongWord?: string;
  /** If not, it goes away as soon as its panel is closed. */
  isThere?: boolean;
  /** The panel that opens below it. */
  children: ReactNode;
};

/** A sign in the top bar for what goes on in all of Grooverr, with a panel that says more. It is gray, and only its dot has a color (ADR-0049). */
export function Sign({ name, icon: Icon, working = 0, wrong = 0, wrongWord, isThere = true, children }: SignProps) {
  const [isOpen, setIsOpen] = useState(false);
  if (!isThere && !isOpen) return null;
  const label = [name, working > 0 && `${working} at work`, wrong > 0 && `${wrong} ${wrongWord}`];
  return (
    <Popover open={isOpen} onOpenChange={setIsOpen}>
      <PopoverTrigger asChild>
        <Button
          variant="ghost"
          className="min-w-9 gap-1.5 px-2 text-muted-foreground tabular-nums aria-expanded:bg-accent"
          aria-label={label.filter(Boolean).join(", ")}
          title={name}
        >
          <span className="relative">
            <Icon />
            {wrong > 0 && <span className="absolute -top-1 -right-1 size-2 rounded-full bg-destructive" />}
          </span>
          {working > 0 && working}
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        aria-label={name}
        className="grid max-h-[70dvh] w-[calc(100vw-1rem)] max-w-md gap-3 overflow-y-auto"
        // A link leads away from here, so the panel is done.
        onClick={({ target }) => target instanceof Element && target.closest("a") && setIsOpen(false)}
      >
        <h2 className="font-title text-base">{name}</h2>
        {children}
      </PopoverContent>
    </Popover>
  );
}
