import { SelectBox } from "@/components/table/select-box";

export default (
  <div className="flex gap-4">
    <SelectBox aria-label="Not selected" checked={false} readOnly />
    <SelectBox aria-label="Some selected" checked={false} isSome readOnly />
    <SelectBox aria-label="Selected" checked readOnly />
    <SelectBox aria-label="Cannot be selected" checked={false} disabled readOnly />
  </div>
);
