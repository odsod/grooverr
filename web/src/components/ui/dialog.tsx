import { HotkeysProvider } from "@tanstack/react-hotkeys";
import { cn } from "cn";
import { XIcon } from "lucide-react";
import { Dialog as Primitive } from "radix-ui";
import type { ComponentProps } from "react";

import { Button } from "@/components/ui/button";

export const Dialog = Primitive.Root;
export const DialogTrigger = Primitive.Trigger;

type DialogContentProps = ComponentProps<typeof Primitive.Content> & { title: string };

export function DialogContent({ className, title, children, ...props }: DialogContentProps) {
  return (
    <Primitive.Portal>
      <Primitive.Overlay className="fixed inset-0 z-50 bg-background/80" />
      <Primitive.Content
        aria-describedby={undefined}
        className={cn(
          "fixed top-1/2 left-1/2 z-50 grid max-h-[90dvh] w-[calc(100%-2rem)] max-w-md -translate-1/2 gap-4 overflow-y-auto rounded-lg border bg-popover p-5 text-popover-foreground shadow-popover",
          className,
        )}
        {...props}
      >
        <div className="flex items-center justify-between">
          <Primitive.Title className="font-title text-base">{title}</Primitive.Title>
          <Primitive.Close asChild>
            <Button variant="ghost" size="icon" aria-label="Close">
              <XIcon />
            </Button>
          </Primitive.Close>
        </div>
        {/* No key works on what is behind it. */}
        <HotkeysProvider scope="dialog" exclusive>
          {children}
        </HotkeysProvider>
      </Primitive.Content>
    </Primitive.Portal>
  );
}
