const GROUNDS = ["bg-picture-1", "bg-picture-2", "bg-picture-3", "bg-picture-4", "bg-picture-5", "bg-picture-6"];

/** The color behind letters that stand for a picture. The same name has the same one each time. */
export function groundOf(name: string): string | undefined {
  const sum = Array.from(name, (letter) => letter.codePointAt(0) ?? 0).reduce((total, code) => total + code, 0);
  return GROUNDS[sum % GROUNDS.length];
}
