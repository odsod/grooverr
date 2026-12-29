import { cn } from "cn";
import { useId } from "react";

type LogoProps = {
  className?: string;
  /** `small` is for a height below 48 px, where the chrome would be noise. `mono` has the color of the text around it. */
  variant?: "fire" | "small" | "mono";
};

/** The name as a sign: live text in the font of the logo, with fire inside and chrome around it. */
export function Logo({ className, variant = "fire" }: LogoProps) {
  const id = useId();
  const text = {
    x: 194,
    y: 88,
    textAnchor: "middle",
    fontSize: 96,
    letterSpacing: 2,
    strokeLinejoin: "round",
  } as const;
  const fire = `${id}fire`;
  const chrome = `${id}chrome`;
  return (
    <svg viewBox="0 0 396 122" role="img" aria-label="Grooverr" className={cn("font-logo select-none", className)}>
      <defs>
        <linearGradient id={fire}>
          <stop stopColor="var(--logo-fire-from)" />
          <stop offset=".45" stopColor="var(--logo-fire-via)" />
          <stop offset="1" stopColor="var(--logo-fire-to)" />
        </linearGradient>
        <linearGradient id={chrome} x2="0" y2="1">
          <stop stopColor="var(--logo-chrome-light)" />
          <stop offset=".45" stopColor="var(--logo-chrome-mid)" />
          <stop offset=".55" stopColor="var(--logo-chrome-dark)" />
          <stop offset="1" stopColor="var(--logo-chrome-light)" />
        </linearGradient>
      </defs>
      <g transform="translate(19 0) skewX(-12)">
        {variant === "mono" && (
          <text {...text} fill="currentColor">
            grooverr
          </text>
        )}
        {variant === "small" && (
          <text {...text} fill={`url(#${fire})`} stroke="var(--logo-small-line)" strokeWidth="9" paintOrder="stroke">
            grooverr
          </text>
        )}
        {variant === "fire" && (
          <>
            <text {...text} fill="none" stroke="var(--logo-shadow)" strokeWidth="16" transform="translate(2 3)">
              grooverr
            </text>
            <text {...text} fill="none" stroke={`url(#${chrome})`} strokeWidth="12">
              grooverr
            </text>
            <text {...text} fill={`url(#${fire})`} stroke="var(--logo-line)" strokeWidth="3.5" paintOrder="stroke">
              grooverr
            </text>
          </>
        )}
      </g>
    </svg>
  );
}
