import { Input } from "@/components/ui/input";

export default (
  <div className="grid w-80 max-w-full gap-3">
    <Input aria-label="Empty" placeholder="What goes in here" />
    <Input aria-label="Filled" defaultValue="Neon Harbor" />
    <Input aria-label="Wrong" aria-invalid defaultValue="Not right" />
    <Input aria-label="Off" disabled defaultValue="Off" />
  </div>
);
