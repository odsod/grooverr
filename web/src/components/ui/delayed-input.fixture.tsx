import { useState } from "react";

import { DelayedInput } from "@/components/ui/delayed-input";

export default function Delayed() {
  const [value, setValue] = useState("neon");
  return (
    <div className="grid w-80 max-w-full gap-2">
      <DelayedInput aria-label="Search" defaultValue={value} onChange={setValue} />
      <p>Counts: {value}</p>
    </div>
  );
}
