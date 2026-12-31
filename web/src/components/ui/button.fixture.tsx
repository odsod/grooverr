import { HeartIcon } from "lucide-react";

import { Button } from "@/components/ui/button";

export default (
  <div className="flex flex-wrap items-center gap-3 rounded-lg border bg-card p-4">
    <Button>Main action</Button>
    <Button variant="outline">Another action</Button>
    <Button variant="ghost">
      <HeartIcon />
      Quiet action
    </Button>
    <Button variant="ghost" size="icon" aria-label="Heart">
      <HeartIcon />
    </Button>
    <Button variant="outline" size="small">
      In a line
    </Button>
    <Button disabled>Not now</Button>
  </div>
);
