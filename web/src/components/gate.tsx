import type { ReactNode } from "react";

import { Logo } from "@/components/logo";

/** The page before the login: the logo, large, and one form. */
export function Gate({ title, children }: { title: string; children: ReactNode }) {
  return (
    <main className="backdrop backdrop-moving grid min-h-dvh place-items-center p-4">
      <div className="grid w-full max-w-sm gap-6">
        <Logo className="w-full" />
        <div className="grid gap-4 rounded-lg border bg-card p-6 text-card-foreground shadow-glow">
          <h1 className="font-title text-lg">{title}</h1>
          {children}
        </div>
      </div>
    </main>
  );
}
