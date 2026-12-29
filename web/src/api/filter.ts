/** A text in a `filter`, which is CEL. It has the escapes of JSON. */
export function quote(text: string): string {
  return JSON.stringify(text);
}
