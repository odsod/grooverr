import { SyncRuler } from "@/components/sync-ruler";

export default (
  <div className="grid w-64 gap-4 rounded-lg border bg-card p-4">
    <SyncRuler early={9} tone="off" withWords />
    <SyncRuler early={-40} tone="off" />
    <SyncRuler early={0.4} tone="right" />
    <SyncRuler early={7} tone="unsure" />
  </div>
);
