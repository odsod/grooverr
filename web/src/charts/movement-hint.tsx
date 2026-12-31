import { CircleQuestionMarkIcon } from "lucide-react";

import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

/** How the author of itg-3d-dancing-bot rates a chart. Our formula is theirs, with other weights (ADR-0043). */
const ARTICLE = "https://planetbanatt.net/articles/itg_ratings.html";

/** A (?) that says what "Plays like" means, and whose work it is. */
export function MovementHint() {
  return (
    <Popover>
      <PopoverTrigger
        aria-label="What does it mean?"
        className="cursor-pointer rounded-full align-middle outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
      >
        <CircleQuestionMarkIcon className="size-3.5" />
      </PopoverTrigger>
      <PopoverContent className="grid gap-2">
        <p>
          How hard it is to move the feet, on the scale of ITG: 11.4 plays like an 11. It does not say how hard the
          chart is to read.
        </p>
        <p>Use it to compare packs with different scales. Less than one level apart says little.</p>
        <p>It is less exact above 20. A dash means that it is not known, such as below 7.</p>
        <p>
          The method is by ambisinister, with weights of our own:{" "}
          <a
            href={ARTICLE}
            target="_blank"
            rel="noreferrer"
            className="rounded-sm text-primary outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring"
          >
            A Body-Conditioned Model of Difficulty in ITGmania
          </a>
        </p>
      </PopoverContent>
    </Popover>
  );
}
