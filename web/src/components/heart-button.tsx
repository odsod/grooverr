import { cn } from "cn";
import { HeartIcon } from "lucide-react";
import type { ComponentProps } from "react";

import { Button } from "@/components/ui/button";

type HeartButtonProps = Omit<ComponentProps<typeof Button>, "children"> & { on: boolean; name: string };

/** Sets or clears the heart of the player on something with a name. */
export function HeartButton({ on, name, className, ...props }: HeartButtonProps) {
  return (
    <Button
      variant="ghost"
      size="icon"
      aria-pressed={on}
      aria-label={`Heart on ${name}`}
      className={cn(on ? "text-heart hover:text-heart" : "text-muted-foreground", className)}
      {...props}
    >
      <HeartIcon className={cn(on && "fill-current")} />
    </Button>
  );
}
