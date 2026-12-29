import { Switch } from "@/components/ui/switch";

export default (
  <div className="flex gap-4">
    <Switch aria-label="On" defaultChecked />
    <Switch aria-label="Off" />
    <Switch aria-label="On for good" defaultChecked disabled />
    <Switch aria-label="Off for good" disabled />
  </div>
);
