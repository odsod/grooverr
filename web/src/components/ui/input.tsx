import { cn } from "cn";
import type { ComponentProps } from "react";

export function Input({ className, ...props }: ComponentProps<"input">) {
  return (
    <input
      data-slot="input"
      // Each search has its own button to close it, so without that of the browser.
      // `text-base` on a phone: with smaller text, iOS zooms in on the field.
      className={cn(
        "h-9 w-full min-w-0 rounded-md border border-input bg-card px-3 text-base outline-none placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50 [&::-webkit-search-cancel-button]:hidden aria-invalid:border-destructive md:text-sm",
        className,
      )}
      {...props}
    />
  );
}
