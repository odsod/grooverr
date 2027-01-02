import { useState } from "react";

import { MoreButton } from "@/components/more-button";

export default function Fixture() {
  const [isWhole, setIsWhole] = useState(false);
  return <MoreButton isWhole={isWhole} onWhole={setIsWhole} />;
}
