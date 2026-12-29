import { createFileRoute } from "@tanstack/react-router";
import { cn } from "cn";

import { ErrorNotice, Notice } from "@/components/notice";
import { Loading, Page } from "@/components/page";
import { HealthLine } from "@/settings/health-line";
import { BOX, Section } from "@/settings/section";
import { useHealth } from "@/settings/use-health";

export const Route = createFileRoute("/_app/settings/health")({ component: Health });

/** Says if all works, and if not, what to do. */
function Health() {
  const { problems, notes, error } = useHealth();
  return (
    <Page from="Settings" title="Health">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="grid max-w-3xl gap-6">
          {error && <ErrorNotice error={error} />}
          {!problems && !error && <Loading />}
          {problems?.length === 0 && <Notice title="All is well">Nothing needs a person.</Notice>}
          {problems && problems.length > 0 && (
            <Section title="To correct">
              <ul aria-label="To correct" className={cn(BOX, "divide-y border-destructive")}>
                {problems.map((issue) => (
                  <HealthLine key={issue.path} issue={issue} />
                ))}
              </ul>
            </Section>
          )}
          {notes && notes.length > 0 && (
            <Section title="Good to know">
              <ul aria-label="Good to know" className={cn(BOX, "divide-y")}>
                {notes.map((issue) => (
                  <HealthLine key={issue.path} issue={issue} />
                ))}
              </ul>
            </Section>
          )}
        </div>
      </div>
    </Page>
  );
}
