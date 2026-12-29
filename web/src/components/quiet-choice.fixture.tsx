import { GlobeIcon } from "lucide-react";

import { QuietChoice } from "@/components/quiet-choice";

const options = [
  { value: "one", name: "Site One" },
  { value: "two", name: "Site Two" },
];
const props = { icon: <GlobeIcon />, all: "All sites", options, onChange: () => {} };

export default (
  <>
    <QuietChoice {...props} value={undefined} />
    <QuietChoice {...props} value="two" />
  </>
);
