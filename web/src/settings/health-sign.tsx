import { Link } from "@tanstack/react-router";
import { HeartPulseIcon } from "lucide-react";

import { Sign } from "@/components/sign";
import { HealthLine } from "@/settings/health-line";
import { useHealth } from "@/settings/use-health";

/** What an Admin must correct. It is not there if all is well. */
export function HealthSign() {
  const { problems = [] } = useHealth();
  if (problems.length === 0) return null;
  return (
    <Sign name="Health" icon={HeartPulseIcon} wrong={problems.length} wrongWord="to correct">
      <ul aria-label="To correct" className="-mx-3 divide-y border-y">
        {problems.map((issue) => (
          <HealthLine key={issue.path} issue={issue} />
        ))}
      </ul>
      <Link to="/settings/health" className="w-fit text-primary underline-offset-4 hover:underline">
        All about health
      </Link>
    </Sign>
  );
}
