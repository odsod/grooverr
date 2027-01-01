import { cn } from "cn";
import { Popover as Primitive } from "radix-ui";
import type { ComponentProps } from "react";

export const Popover = Primitive.Root;
export const PopoverTrigger = Primitive.Trigger;

/** Escape closes only the popup, and not also the chart that is open behind it. */
export function PopoverContent({ className, ...props }: ComponentProps<typeof Primitive.Content>) {
  return (
    <Primitive.Portal>
      <Primitive.Content
        sideOffset={4}
        collisionPadding={8}
        onEscapeKeyDown={(event) => event.stopPropagation()}
        className={cn(
          "z-50 w-72 rounded-md border bg-popover p-3 text-sm text-popover-foreground shadow-popover outline-none",
          className,
        )}
        {...props}
      />
    </Primitive.Portal>
  );
}
