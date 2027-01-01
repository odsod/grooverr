import { useNavigate, useSearch } from "@tanstack/react-router";
import { useState } from "react";

import { Segments } from "@/components/segments";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

const STYLES = {
  singles: { name: "Singles", stepsType: StepsType.DANCE_SINGLE },
  doubles: { name: "Doubles", stepsType: StepsType.DANCE_DOUBLE },
} as const;
export type PlayStyle = keyof typeof STYLES;

const OPTIONS = (["singles", "doubles"] as const).map((value) => ({ value, name: STYLES[value].name }));

const KEY = "style";

export function readPlayStyle(value: unknown): PlayStyle | undefined {
  return value === "singles" || value === "doubles" ? value : undefined;
}

import { CLOSED } from "@/songs/open-search";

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
    // The open chart is of the other style, and doubles have no "Plays like".
    const cleared = { ...CLOSED, likeMin: undefined, likeMax: undefined };
    void navigate({ to: ".", search: (old) => ({ ...old, style, ...cleared }), replace: true });
  };
  return <Segments label="Style" options={OPTIONS} value={chosen} onChange={choose} />;
}
