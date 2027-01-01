import { HotkeysProvider } from "@tanstack/react-hotkeys";
import { cn } from "cn";
import { Popover as Primitive } from "radix-ui";
import type { ComponentProps } from "react";

export const Popover = Primitive.Root;
export const PopoverTrigger = Primitive.Trigger;

/** While it is open, no key works on what is behind it. So Escape closes only the popup, and arrows move only what is in it. */
export function PopoverContent({ className, children, ...props }: ComponentProps<typeof Primitive.Content>) {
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
      >
        <HotkeysProvider scope="popup" exclusive>
          {children}
        </HotkeysProvider>
      </Primitive.Content>
    </Primitive.Portal>
  );
}
