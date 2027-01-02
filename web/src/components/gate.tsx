import { cn } from "cn";
import type { ReactNode } from "react";

import { Logo } from "@/components/logo";

type GateProps = {
  title: string;
  /** For a list, and not a form. */
  isWide?: boolean;
  children: ReactNode;
};

/** A page before the places of Grooverr, such as the login: the logo, large, and one thing to do. */
export function Gate({ title, isWide = false, children }: GateProps) {
  return (
    <main className="backdrop backdrop-moving grid min-h-dvh place-items-center p-4">
      <div className={cn("grid w-full grid-cols-1 gap-6", isWide ? "max-w-xl" : "max-w-sm")}>
        <Logo className="mx-auto w-full max-w-sm" />
        <div className="grid grid-cols-1 gap-4 rounded-lg border bg-card p-6 text-card-foreground shadow-glow">
          <h1 className="font-title text-lg">{title}</h1>
          {children}
        </div>
      </div>
    </main>
  );
}
