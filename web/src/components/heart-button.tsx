import { cn } from "cn";
import { HeartIcon } from "lucide-react";
import type { ComponentProps } from "react";

import { Button } from "@/components/ui/button";

type HeartButtonProps = Omit<ComponentProps<typeof Button>, "children" | "onChange" | "onClick"> & {
  on: boolean;
  name: string;
  /** Not set if it cannot change, such as in a game that is read-only. Then only a heart that is there shows. */
  onChange: ((on: boolean) => void) | undefined;
};

/** Sets or clears the heart of the player on something with a name. */
export function HeartButton({ on, name, onChange, className, ...props }: HeartButtonProps) {
  if (!on && !onChange) return null;
  return (
    <Button
      variant="ghost"
      size="icon"
      aria-pressed={on}
      aria-label={`Heart on ${name}`}
      disabled={!onChange}
      onClick={() => onChange?.(!on)}
      className={cn(on ? "text-heart hover:text-heart" : "text-muted-foreground", className)}
      {...props}
    >
      <HeartIcon className={cn(on && "fill-current")} />
    </Button>
  );
}
