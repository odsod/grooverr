import { useState } from "react";

import { HeartButton } from "@/components/heart-button";

export default function Hearts() {
  const [on, setOn] = useState(true);
  return (
    <div className="flex rounded-lg border bg-card p-2">
      <HeartButton on={on} name="Neon Harbor" onClick={() => setOn(!on)} />
      <HeartButton on={!on} name="Paper Comet" onClick={() => setOn(!on)} />
      <HeartButton on={false} name="Glass Runner" disabled />
    </div>
  );
}
