import { useNavigate, useSearch } from "@tanstack/react-router";
import { useState } from "react";

import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

const STYLES = {
  singles: { name: "Singles", stepsType: StepsType.DANCE_SINGLE },
  doubles: { name: "Doubles", stepsType: StepsType.DANCE_DOUBLE },
} as const;
export type PlayStyle = keyof typeof STYLES;

const KEY = "style";

export function readPlayStyle(value: unknown): PlayStyle | undefined {
  return value === "singles" || value === "doubles" ? value : undefined;
}

/** One pad or two, for all songs that show. The address says it, or else the last choice in this browser. */
export function usePlayStyle() {
  const { style } = useSearch({ from: "/_app" });
  const [saved] = useState(() => readPlayStyle(localStorage.getItem(KEY)));
  const chosen = style ?? saved ?? "singles";
  return { style: chosen, ...STYLES[chosen] };
}

/** As the game asks before the songs show. */
export function PlayStyleSwitch() {
  const { style: chosen } = usePlayStyle();
  const navigate = useNavigate();
  const choose = (style: PlayStyle) => {
    localStorage.setItem(KEY, style);
    // The open chart is of the other style.
    void navigate({ to: ".", search: (old) => ({ ...old, style, chart: undefined }), replace: true });
  };
  return (
    <fieldset aria-label="Style" className="flex w-fit rounded-md border border-input bg-card p-0.5">
      {(["singles", "doubles"] as const).map((style) => (
        <button
          key={style}
          type="button"
          aria-pressed={style === chosen}
          onClick={() => choose(style)}
          className="h-7.5 cursor-pointer rounded-sm px-2.5 font-display text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring aria-pressed:bg-primary aria-pressed:text-primary-foreground"
        >
          {STYLES[style].name}
        </button>
      ))}
    </fieldset>
  );
}
