import type { ReactNode } from "react";

import { BOX, Section } from "@/settings/section";
import { useSites } from "@/settings/use-sites";

const DEADSYNC = "https://www.deadsync.dance";
/** The page that DeadSync itself links to. */
const COFFEE = "https://www.buymeacoffee.com/PerfectTaste";
const NAMES = new Intl.ListFormat("en-GB");

/** Whose work Grooverr is made from. The sites come from the server, so a new one gets its thanks too, and also one that is off. */
export function Thanks() {
  const { data = [] } = useSites();
  const sites = data.toSorted((a, b) => a.displayName.localeCompare(b.displayName));
  const pages = new Map(sites.map(({ displayName, pageUrl }) => [displayName, pageUrl]));
  return (
    <Section title="Thanks">
      <div className={`${BOX} grid gap-2 p-3`}>
        <p>
          Grooverr is built from parts of <Out to={DEADSYNC}>DeadSync</Out>.{" "}
          <Out to={COFFEE}>Buy its author a coffee</Out>.
        </p>
        {sites.length > 0 && (
          <p>
            Discover works because of{" "}
            {NAMES.formatToParts(pages.keys()).map(({ type, value }) =>
              type === "element" ? (
                <Out key={value} to={pages.get(value)}>
                  {value}
                </Out>
              ) : (
                value
              ),
            )}
            . Support them too.
          </p>
        )}
      </div>
    </Section>
  );
}

function Out({ to, children }: { to: string | undefined; children: ReactNode }) {
  return (
    <a
      href={to}
      target="_blank"
      rel="noreferrer"
      className="rounded-sm text-primary outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
    >
      {children}
    </a>
  );
}
