import { ChevronDownIcon, ChevronUpIcon } from "lucide-react";

import { Button } from "@/components/ui/button";

type MoreButtonProps = { isWhole: boolean; onWhole: (isWhole: boolean) => void };

/** Shows the rest of the details of a song. Only on a phone, where they start small so that the list keeps its place (ADR-0033). */
export function MoreButton({ isWhole, onWhole }: MoreButtonProps) {
  return (
    <Button
      variant="ghost"
      aria-expanded={isWhole}
      className="text-muted-foreground md:hidden"
      onClick={() => onWhole(!isWhole)}
    >
      {isWhole ? "Less" : "More"}
      {isWhole ? <ChevronDownIcon /> : <ChevronUpIcon />}
    </Button>
  );
}
