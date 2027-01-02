import { useId } from "react";

import { Switch } from "@/components/ui/switch";

type ChoiceRowProps = {
  title: string;
  text: string;
  isOn: boolean;
  /** Not set for a person who cannot change it. */
  onChange: ((isOn: boolean) => void) | undefined;
};

/** Something that Grooverr does with the library, on or off. */
export function ChoiceRow({ title, text, isOn, onChange }: ChoiceRowProps) {
  const id = useId();
  return (
    <div className="flex items-center gap-3 border-t pt-2 first:border-t-0 first:pt-0">
      <div className="min-w-0 flex-1">
        <h3 id={id} className="font-medium">
          {title}
        </h3>
        <p className="text-muted-foreground">{text}</p>
      </div>
      <Switch aria-labelledby={id} checked={isOn} disabled={!onChange} onCheckedChange={onChange} />
    </div>
  );
}
