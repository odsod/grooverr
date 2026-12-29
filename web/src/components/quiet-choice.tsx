import { ChevronDownIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

type QuietChoiceProps = {
  icon: ReactNode;
  /** The usual choice, such as `All folders`. */
  all: string;
  /** The other choices. */
  options: { value: string; name: string }[];
  /** Not set for the usual choice. */
  value: string | undefined;
  onChange: (value: string | undefined) => void;
};

/** The usual choice, or another one. Not there if there is no other. */
export function QuietChoice({ icon, all, options, value, onChange }: QuietChoiceProps) {
  if (options.length === 0) return null;
  const chosen = options.find((option) => option.value === value);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        {/* Another choice leaves something out or shows somebody else, so it gets a line. */}
        <Button variant={chosen ? "outline" : "ghost"} className={chosen ? "border-primary" : "text-muted-foreground"}>
          {icon}
          {chosen?.name ?? all}
          <ChevronDownIcon />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuRadioGroup value={value ?? ""} onValueChange={(next) => onChange(next === "" ? undefined : next)}>
          <DropdownMenuRadioItem value="">{all}</DropdownMenuRadioItem>
          {options.map((option) => (
            <DropdownMenuRadioItem key={option.value} value={option.value}>
              {option.name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
