/** The short names that players use. A site without one shows its whole name. */
const SHORT = new Map([
  ["StepManiaOnline", "SMO"],
  ["Zenius-I-vanisher", "ZIv"],
  ["Etterna Online", "EO"],
  ["ITGdb", "ITG"],
  ["reenigne mirror", "RM"],
  ["Simfile Archive", "SA"],
]);

/** Which site has it, so short that it fits on a phone. */
export function SiteBadge({ name }: { name: string }) {
  return (
    <abbr
      title={name}
      className="shrink-0 rounded-sm border border-input px-1 font-display text-foreground no-underline"
    >
      {SHORT.get(name) ?? name}
    </abbr>
  );
}
