import { ResultTabs } from "@/components/result-tabs";

const tabs = [
  { type: "all", name: "All", total: undefined },
  { type: "packs", name: "Packs", total: 0 },
  { type: "songs", name: "Songs", total: 1234 },
];

export default (
  <>
    <ResultTabs tabs={tabs} value="all" onChange={() => {}} />
    <ResultTabs tabs={tabs} value="packs" onChange={() => {}} />
  </>
);
