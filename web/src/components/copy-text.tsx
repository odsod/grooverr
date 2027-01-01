import { type ReactNode, useState } from "react";

import { Button } from "@/components/ui/button";

type CopyTextProps = {
  name: string;
  text: string;
  rows: number;
  /** More buttons, after the one that copies. */
  children?: ReactNode;
};

/** A text to take to another program. */
export function CopyText({ name, text, rows, children }: CopyTextProps) {
  const [isCopied, setIsCopied] = useState(false);
  // A browser gives this only to a page with HTTPS. Without it, a person copies the text.
  const canCopy = window.isSecureContext;
  return (
    <div className="grid w-full gap-3">
      <textarea
        aria-label={name}
        readOnly
        rows={rows}
        value={text}
        onFocus={({ target }) => target.select()}
        className="w-full resize-none rounded-md border border-input bg-muted p-2 font-mono text-xs text-foreground outline-none wrap-anywhere focus-visible:ring-2 focus-visible:ring-ring"
      />
      <div className="flex justify-end gap-2">
        {canCopy && (
          <Button
            variant="outline"
            onClick={() => void navigator.clipboard.writeText(text).then(() => setIsCopied(true))}
          >
            {isCopied ? "Copied" : "Copy"}
          </Button>
        )}
        {children}
      </div>
    </div>
  );
}
