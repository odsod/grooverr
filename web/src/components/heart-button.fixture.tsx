import { useState } from "react";

import { HeartButton } from "@/components/heart-button";

export default function Hearts() {
  const [on, setOn] = useState(true);
  return (
    <div className="flex rounded-lg border bg-card p-2">
      <HeartButton on={on} name="Neon Harbor" onChange={setOn} />
      <HeartButton on={!on} name="Paper Comet" onChange={(next) => setOn(!next)} />
      <HeartButton on name="Glass Runner" onChange={undefined} />
    </div>
  );
}
